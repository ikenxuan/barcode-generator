use semver::Version;
use std::{env, error::Error, fs, io, process::Command};
use toml_edit::{DocumentMut, value};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const REPO: &str = "https://github.com/ikenxuan/barcode-generator";
const APPSTREAM: &str = "packaging/bargen.appdata.xml";
const LOG: &str = "CHANGELOG.md";
const GROUPS: &[(&str, &str)] = &[
    ("feat", "✨ 新功能"),
    ("fix", "🐛 错误修复"),
    ("perf", "⚡ 性能优化"),
    ("refactor", "♻️ 代码重构"),
    ("docs", "📚 文档"),
    ("test", "✅ 测试"),
    ("build", "📦 构建"),
    ("ci", "🎡 持续集成"),
    ("chore", "🔧 维护"),
    ("other", "其他变更"),
];

fn git(args: &[&str]) -> Result<String> {
    let output = Command::new("git").args(args).output()?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(String::from_utf8(output.stdout)?.trim_end().to_owned())
}

fn parse_tag(tag: &str) -> Result<Version> {
    let version = Version::parse(tag.strip_prefix('v').ok_or("标签必须为 v<版本>")?)?;
    if !version.build.is_empty() {
        return Err("不支持附加构建元数据".into());
    }
    Ok(version)
}

fn changelog_parts(log: &str) -> Result<(&str, &str, &str)> {
    let first = log.find("\n## ").ok_or("无法定位历史日志")?;
    let (intro, history) = log.split_at(first);
    if let Some(notes) = history.strip_prefix("\n## 未发布") {
        let next = notes.find("\n## ").ok_or("未发布说明后缺少历史日志")?;
        return Ok((intro.trim_end(), notes[..next].trim(), &notes[next..]));
    }
    Ok((intro.trim_end(), "", history))
}

fn changes(log: &str, since: &str, version: &Version, date: &str, notes: &str) -> String {
    let mut groups = vec![Vec::new(); GROUPS.len()];
    for line in log.lines() {
        let Some((hash, subject)) = line.split_once('\t') else {
            continue;
        };
        if subject.starts_with("chore(release):") || subject.starts_with("chore: release v") {
            continue;
        }
        let (prefix, message) = subject.split_once(':').unwrap_or(("other", subject));
        let kind = prefix.split(['(', '!']).next().unwrap_or("");
        let group = GROUPS
            .iter()
            .position(|(key, _)| *key == kind)
            .unwrap_or(GROUPS.len() - 1);
        let scope = prefix
            .split_once('(')
            .and_then(|(_, tail)| tail.split_once(')'))
            .map(|(name, _)| format!("**{name}**: "))
            .unwrap_or_default();
        let warning = if prefix.ends_with('!') {
            "**破坏性变更** · "
        } else {
            ""
        };
        let summary = if group == GROUPS.len() - 1 {
            subject
        } else {
            message.trim()
        };
        let short = hash.chars().take(7).collect::<String>();
        groups[group].push(format!(
            "- {warning}{scope}{summary} ([{short}]({REPO}/commit/{hash}))"
        ));
    }
    let mut entry = format!("## [{version}]({REPO}/compare/{since}...v{version}) ({date})");
    if !notes.is_empty() {
        entry.push_str("\n\n");
        entry.push_str(notes);
    } else if groups.iter().all(Vec::is_empty) {
        entry.push_str(&format!("\n\n自 {since} 以来没有新的非发版提交。"));
    }
    for ((_, heading), items) in GROUPS.iter().zip(groups) {
        if !items.is_empty() {
            entry.push_str(&format!("\n\n### {heading}\n\n{}", items.join("\n")));
        }
    }
    entry
}

fn section<'text>(log: &'text str, version: &Version) -> Result<&'text str> {
    let prefix = format!("## [{version}](");
    let start = log
        .match_indices(&prefix)
        .find(|(offset, _)| *offset == 0 || log[..*offset].ends_with('\n'))
        .ok_or("CHANGELOG.md 缺少当前版本")?
        .0;
    let entry = log[start..].split("\n## ").next().unwrap().trim();
    if !entry.contains('\n') {
        return Err("更新日志为空".into());
    }
    Ok(entry)
}

fn guard() -> Result<()> {
    if git(&["branch", "--show-current"])? != "main" || !git(&["status", "--porcelain"])?.is_empty()
    {
        return Err("请在干净的 main 分支上发版".into());
    }
    git(&["fetch", "origin", "main", "--tags"])?;
    if git(&["rev-parse", "HEAD"])? != git(&["rev-parse", "origin/main"])? {
        return Err("请先同步 main 和 origin/main".into());
    }
    Ok(())
}

fn main() -> Result<()> {
    env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))?;
    let args = env::args().skip(1).collect::<Vec<_>>();
    let mut manifest = fs::read_to_string("Cargo.toml")?.parse::<DocumentMut>()?;
    let current = Version::parse(
        manifest["package"]["version"]
            .as_str()
            .ok_or("Cargo.toml 版本缺失")?,
    )?;
    let log = fs::read_to_string(LOG)?;
    let metadata = fs::read_to_string(APPSTREAM)?;
    let releases = metadata
        .split_once("<releases>")
        .ok_or("缺少 AppStream releases")?
        .1
        .trim_start();
    if !releases.starts_with(&format!("<release version=\"{current}\"")) {
        return Err("AppStream 与 Cargo 版本不一致".into());
    }
    let params = args.iter().map(String::as_str).collect::<Vec<_>>();
    let usage = "用法: --dry --to X.Y.Z [--from vX.Y.Z] | --prepare --to X.Y.Z | --notes vX.Y.Z | --version";
    let (dry, target, from) = match params.as_slice() {
        ["--version"] => {
            println!("{current}");
            return Ok(());
        }
        ["--notes", tag] => {
            if parse_tag(tag)? != current {
                return Err("标签与 Cargo 版本不一致".into());
            }
            println!("{}", section(&log, &current)?);
            return Ok(());
        }
        ["--dry", "--to", target] => (true, *target, None),
        ["--dry", "--to", target, "--from", tag] => (true, *target, Some(*tag)),
        ["--prepare", "--to", target] => (false, *target, None),
        _ => return Err(usage.into()),
    };
    let tag = format!("v{target}");
    let next = parse_tag(&tag)?;
    if !dry {
        guard()?;
    }
    let previous = git(&[
        "describe",
        "--tags",
        "--abbrev=0",
        "--match",
        "v[0-9]*",
        "HEAD",
    ])?;
    if next <= current
        || next <= parse_tag(&previous)?
        || !git(&["tag", "--list", &tag])?.is_empty()
    {
        return Err("版本必须递增且标签不能重复".into());
    }
    let since = from.unwrap_or(&previous);
    parse_tag(since)?;
    let commits = git(&[
        "log",
        "--no-merges",
        "--format=%H%x09%s",
        &format!("{since}..HEAD"),
    ])?;
    let date = time::OffsetDateTime::now_utc().date();
    let (intro, notes, history) = changelog_parts(&log)?;
    let entry = changes(&commits, since, &next, &date.to_string(), notes);
    println!("{entry}");
    if dry {
        return Ok(());
    }
    let mut answer = String::new();
    println!("输入 {tag} 确认写入版本、提交和创建本地标签（不会推送）：");
    io::stdin().read_line(&mut answer)?;
    if answer.trim() != tag {
        return Err("已取消".into());
    }
    let release_type = if next.pre.is_empty() {
        "stable"
    } else {
        "development"
    };
    let release = format!(
        "<releases>\n      <release version=\"{next}\" date=\"{date}\" type=\"{release_type}\">\n        <url type=\"details\">{REPO}/releases/tag/{tag}</url>\n      </release>"
    );
    manifest["package"]["version"] = value(target);
    fs::write("Cargo.toml", manifest.to_string())?;
    fs::write(APPSTREAM, metadata.replacen("<releases>", &release, 1))?;
    fs::write(LOG, format!("{intro}\n\n{entry}\n{history}"))?;
    if !Command::new("cargo")
        .args(["update", "--offline", "-p", "bargen"])
        .status()?
        .success()
    {
        return Err("更新 Cargo.lock 失败，请检查版本文件；未提交".into());
    }
    git(&["add", "Cargo.toml", "Cargo.lock", LOG, APPSTREAM])?;
    git(&["commit", "-m", &format!("chore(release): {tag}")])?;
    git(&["tag", &tag])?;
    println!("本地标签已就绪。手动发布：git push --atomic origin main {tag}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_and_extract_exact_tag() {
        let version = parse_tag("v3.0.0-rc.1").unwrap();
        let entry = changes(
            "abcdef12\tfix(ui): 窗口\n12345678\tfeat!: 迁移\n12121212\tchore(release): v2\n",
            "v2.0.0",
            &version,
            "2026-12-31",
            "",
        );
        assert!(entry.find("新功能").unwrap() < entry.find("错误修复").unwrap());
        assert!(
            entry.contains("**ui**: 窗口")
                && entry.contains("破坏性变更")
                && !entry.contains("12121212")
        );
        let log = format!("# Changelog\n\n{entry}\n\n## [2.0.0](...)\n\nold");
        assert_eq!(section(&log, &version).unwrap(), entry);
        assert!(section(&log, &parse_tag("v3.0.0").unwrap()).is_err());
        assert!(parse_tag("3.0.0").is_err());
        assert!(parse_tag("v2.0.0+build").is_err());
    }

    #[test]
    fn unpublished_notes_are_included_once_and_not_in_previous_release() {
        let log = "# Changelog\r\n\r\n## 未发布\r\n\r\n### 摘要\r\n原生窗口\r\n\r\n## [2.0.0](...)\r\n\r\n旧版";
        let previous = parse_tag("v2.0.0").unwrap();
        let version = parse_tag("v2.1.0").unwrap();
        let (intro, notes, history) = changelog_parts(log).unwrap();
        let entry = changes(
            "abc1234\tfeat: 编辑",
            "v2.0.0",
            &version,
            "2026-12-31",
            notes,
        );
        let updated = format!("{intro}\n\n{entry}\n{history}");
        assert_eq!(
            section(&updated, &previous).unwrap(),
            section(log, &previous).unwrap()
        );
        assert_eq!(updated.matches("原生窗口").count(), 1);
        assert!(section(&updated, &version).unwrap().contains("原生窗口"));
        assert!(entry.contains("编辑"));
        assert_eq!(changelog_parts(&updated).unwrap().1, "");
    }
}
