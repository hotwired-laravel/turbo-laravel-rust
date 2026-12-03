//! `turbo:install`, which sets up an application's frontend for Turbo.

use std::path::Path;

use laravel::ErrorContext as _;
use laravel::console::{Console, clap};
use laravel::process::Process;

const ELEMENT: &str = include_str!("../resources/js/turbo-echo-stream-source.js");
const ECHO: &str = include_str!("../resources/js/echo.js");

/// The entry files the command looks for in `resources/js`, in order.
const ENTRY_FILES: [&str; 4] = ["app.ts", "app.tsx", "app.js", "app.jsx"];

const TURBO_IMPORT: &str = "import '@hotwired/turbo'";
const ECHO_IMPORT: &str = "import './echo'";
const ELEMENT_IMPORT: &str = "import './elements/turbo-echo-stream-source'";

const CSRF_META: &str = r#"<meta name="csrf-token" content="{{ csrf_token() }}">"#;

/// The variables `echo.js` reads, each set from the server's own.
const REVERB_VARIABLES: [(&str, &str); 4] = [
    ("VITE_REVERB_APP_KEY", "REVERB_APP_KEY"),
    ("VITE_REVERB_HOST", "REVERB_HOST"),
    ("VITE_REVERB_PORT", "REVERB_PORT"),
    ("VITE_REVERB_SCHEME", "REVERB_SCHEME"),
];

/// Install Turbo's frontend: the npm packages, the stream source element and Echo, and the agent
/// skills.
#[derive(clap::Parser)]
#[command(name = "turbo:install")]
pub(crate) struct Install {
    /// Leave out Echo, for applications that don't broadcast streams.
    #[arg(long)]
    without_broadcasting: bool,
    /// Replace the stream source element if it exists.
    #[arg(long)]
    force: bool,
    /// Don't install the npm packages.
    #[arg(long)]
    no_install: bool,
    /// Don't publish the agent skills.
    #[arg(long)]
    without_skills: bool,
}

#[laravel::console::command]
impl Install {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let config = laravel::config();
        let base = config.app.base_path.clone();
        let js = config.app.resource_path("js");
        let show = |path: &Path| path.strip_prefix(&base).unwrap_or(path).display().to_string();

        let Some(entry) = ENTRY_FILES.iter().map(|file| js.join(file)).find(|path| path.is_file()) else {
            console.error(format!(
                "Couldn't find resources/js/app.ts, app.tsx, app.js or app.jsx. Create one, then run \
                 `turbo:install` again, or import these from your entry file:\n\n{TURBO_IMPORT}\n{ECHO_IMPORT}\n{ELEMENT_IMPORT}"
            ));
            return Ok(1);
        };
        let source = read(&entry)?;

        let element = js.join("elements/turbo-echo-stream-source.js");
        if element.exists() && !self.force {
            console.info(format!(
                "Skipped {}: it exists. Pass --force to replace it.",
                show(&element)
            ));
        } else {
            write(&element, ELEMENT)?;
            console.info(format!("Wrote {}", show(&element)));
        }

        let mut imports = vec![TURBO_IMPORT];
        if !self.without_broadcasting {
            let echo = js.join("echo.js");
            if imports_module(&source, "./echo") {
                console.info(format!("Skipped {}: {} imports it.", show(&echo), show(&entry)));
            } else if echo.exists() || source.contains("new Echo(") || source.contains("configureEcho(") {
                console.warn(format!(
                    "Skipped {}: the application already configures Echo. The stream source element \
                     needs `window.Echo`, so make sure your setup sets it.",
                    show(&echo)
                ));
            } else {
                write(&echo, ECHO)?;
                console.info(format!("Wrote {}", show(&echo)));
                imports.push(ECHO_IMPORT);
            }

            for file in [".env", ".env.example"] {
                let path = base.join(file);
                if !path.is_file() {
                    continue;
                }
                if let Some(contents) = with_reverb_variables(&read(&path)?) {
                    write(&path, &contents)?;
                    console.info(format!("Added the VITE_REVERB_* variables to {file}"));
                }
            }
        }
        imports.push(ELEMENT_IMPORT);

        match with_imports(&source, &imports) {
            Some(updated) => {
                write(&entry, &updated)?;
                console.info(format!("Updated {}", show(&entry)));
            }
            None => console.info(format!("Skipped {}: it imports Turbo already.", show(&entry))),
        }

        let layout = config.app.resource_path("views/app.html");
        if layout.is_file() {
            match with_csrf_meta(&read(&layout)?) {
                Ok(Some(updated)) => {
                    write(&layout, &updated)?;
                    console.info(format!("Added the csrf-token meta tag to {}", show(&layout)));
                }
                Ok(None) => console.info(format!("Skipped {}: it has a csrf-token meta tag.", show(&layout))),
                Err(()) => console.warn(format!("Add {CSRF_META} to the <head> of {}.", show(&layout))),
            }
        } else {
            console.warn(format!(
                "Add {CSRF_META} to the <head> of your layout, for Turbo's form submissions."
            ));
        }

        if !self.without_skills {
            crate::skills::publish(&base, console)?;
        }

        if !self.no_install {
            let manager = PackageManager::detect(&base);
            let command = manager.add_command(&packages(self.without_broadcasting));
            console.step(format!("Running `{}`...", command.join(" ")));

            let quiet = console.is_quiet();
            let result = Process::new(command.clone())
                .path(&base)
                .forever()
                .on_output(move |output| {
                    if !quiet {
                        eprint!("{}", output.text());
                    }
                })
                .run()
                .await?;
            if result.failed() {
                console.error(format!(
                    "`{}` failed. Run it yourself to finish installing.",
                    command.join(" ")
                ));
                return Ok(1);
            }
        }

        console.success("Turbo installed.");
        let mut next = vec!["Run `npm run dev`, or `laravel dev`.".to_owned()];
        if !self.without_broadcasting {
            next.push("Set REVERB_APP_KEY, REVERB_HOST, REVERB_PORT and REVERB_SCHEME in .env.".to_owned());
            next.push("Authorize the channels pages subscribe to in src/routes/channels.rs.".to_owned());
        }
        console.note("Next steps", next.join("\n"));

        Ok(0)
    }
}

fn read(path: &Path) -> laravel::Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("failed to read `{}`", path.display()))
}

fn write(path: &Path, contents: &str) -> laravel::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("failed to create `{}`", parent.display()))?;
    }
    std::fs::write(path, contents).with_context(|| format!("failed to write `{}`", path.display()))
}

/// The npm packages to install.
fn packages(without_broadcasting: bool) -> Vec<&'static str> {
    if without_broadcasting {
        vec!["@hotwired/turbo"]
    } else {
        vec!["@hotwired/turbo", "laravel-echo", "pusher-js"]
    }
}

/// The package manager an application uses, from its lockfile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PackageManager {
    Npm,
    Pnpm,
    Yarn,
    Bun,
}

impl PackageManager {
    fn detect(base: &Path) -> Self {
        let has = |file: &str| base.join(file).is_file();
        if has("pnpm-lock.yaml") {
            Self::Pnpm
        } else if has("yarn.lock") {
            Self::Yarn
        } else if has("bun.lock") || has("bun.lockb") {
            Self::Bun
        } else {
            Self::Npm
        }
    }

    fn add_command(self, packages: &[&str]) -> Vec<String> {
        let (program, verb) = match self {
            Self::Npm => ("npm", "install"),
            Self::Pnpm => ("pnpm", "add"),
            Self::Yarn => ("yarn", "add"),
            Self::Bun => ("bun", "add"),
        };
        [program, verb]
            .into_iter()
            .chain(packages.iter().copied())
            .map(str::to_owned)
            .collect()
    }
}

/// Whether `source` imports `module`, in either kind of quotes.
fn imports_module(source: &str, module: &str) -> bool {
    source.contains(&format!("'{module}'")) || source.contains(&format!("\"{module}\""))
}

/// The module an import line names, such as `./echo` for `import './echo'`.
fn module(import: &str) -> &str {
    import.trim_start_matches("import ").trim_matches('\'')
}

/// `source` with the missing imports added after its last import statement, or `None` when it has
/// them all.
fn with_imports(source: &str, imports: &[&str]) -> Option<String> {
    let missing: Vec<&str> = imports
        .iter()
        .copied()
        .filter(|import| !imports_module(source, module(import)))
        .collect();
    if missing.is_empty() {
        return None;
    }

    let lines: Vec<&str> = source.lines().collect();
    let mut after = 0;
    let mut in_import = false;
    for (index, line) in lines.iter().enumerate() {
        let line = line.trim_start();
        if line.starts_with("import ") || line.starts_with("import{") {
            in_import = true;
        }
        // An import ends at its module name, which may come lines after `import {`.
        if in_import && (line.contains(" from ") || line.starts_with("} from") || is_side_effect_import(line)) {
            in_import = false;
            after = index + 1;
        }
    }

    let mut updated: Vec<&str> = lines[..after].to_vec();
    updated.extend(&missing);
    // Without other imports, a blank line separates the new ones from the code.
    if after == 0 && !lines.is_empty() {
        updated.push("");
    }
    updated.extend(&lines[after..]);

    let mut updated = updated.join("\n");
    updated.push('\n');
    Some(updated)
}

fn is_side_effect_import(line: &str) -> bool {
    line.starts_with("import '") || line.starts_with("import \"")
}

/// `contents` with any missing `VITE_REVERB_*` variables added, or `None` when it has them all.
fn with_reverb_variables(contents: &str) -> Option<String> {
    let missing: Vec<String> = REVERB_VARIABLES
        .iter()
        .filter(|(name, _)| {
            !contents
                .lines()
                .any(|line| line.trim_start().starts_with(&format!("{name}=")))
        })
        .map(|(name, from)| format!("{name}=\"${{{from}}}\""))
        .collect();
    if missing.is_empty() {
        return None;
    }

    let mut updated = contents.to_owned();
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    if !updated.is_empty() && !updated.ends_with("\n\n") {
        updated.push('\n');
    }
    updated.push_str(&missing.join("\n"));
    updated.push('\n');
    Some(updated)
}

/// `layout` with the CSRF meta tag before `</head>`, `None` when it has one, or an error when it
/// has no `</head>`.
fn with_csrf_meta(layout: &str) -> Result<Option<String>, ()> {
    if layout.contains(r#"name="csrf-token""#) {
        return Ok(None);
    }

    let head = layout.find("</head>").ok_or(())?;
    let line_start = layout[..head].rfind('\n').map_or(0, |index| index + 1);
    let indent = &layout[line_start..head];

    // On its own line, the tag goes on a line above `</head>`, indented one level deeper.
    let updated = if indent.trim().is_empty() {
        format!(
            "{}{indent}    {CSRF_META}\n{}",
            &layout[..line_start],
            &layout[line_start..]
        )
    } else {
        format!("{}{CSRF_META}{}", &layout[..head], &layout[head..])
    };
    Ok(Some(updated))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_managers_come_from_the_lockfile() {
        let dir = std::env::temp_dir().join(format!("turbo-install-pm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(PackageManager::detect(&dir), PackageManager::Npm);

        for (lockfile, manager) in [
            ("bun.lockb", PackageManager::Bun),
            ("yarn.lock", PackageManager::Yarn),
            ("pnpm-lock.yaml", PackageManager::Pnpm),
        ] {
            std::fs::write(dir.join(lockfile), "").unwrap();
            assert_eq!(PackageManager::detect(&dir), manager);
        }
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            PackageManager::Npm.add_command(&["@hotwired/turbo"]),
            ["npm", "install", "@hotwired/turbo"]
        );
        assert_eq!(PackageManager::Pnpm.add_command(&["a", "b"]), ["pnpm", "add", "a", "b"]);
    }

    #[test]
    fn imports_go_after_the_last_import() {
        let source = "import '../css/app.css';\nimport {\n    createInertiaApp,\n} from '@inertiajs/react';\n\ncreateInertiaApp();\n";
        let updated = with_imports(source, &[TURBO_IMPORT, ELEMENT_IMPORT]).unwrap();

        assert_eq!(
            updated,
            "import '../css/app.css';\nimport {\n    createInertiaApp,\n} from '@inertiajs/react';\nimport '@hotwired/turbo'\nimport './elements/turbo-echo-stream-source'\n\ncreateInertiaApp();\n"
        );
        assert_eq!(with_imports(&updated, &[TURBO_IMPORT, ELEMENT_IMPORT]), None);
    }

    #[test]
    fn imports_go_first_without_other_imports() {
        assert_eq!(with_imports("", &[TURBO_IMPORT]).unwrap(), "import '@hotwired/turbo'\n");
        assert_eq!(
            with_imports("console.log(1)\n", &[TURBO_IMPORT]).unwrap(),
            "import '@hotwired/turbo'\n\nconsole.log(1)\n"
        );
        assert_eq!(with_imports("import \"@hotwired/turbo\";\n", &[TURBO_IMPORT]), None);
    }

    #[test]
    fn missing_reverb_variables_are_added() {
        let env = "APP_NAME=Laravel\nVITE_REVERB_HOST=\"${REVERB_HOST}\"\n";
        let updated = with_reverb_variables(env).unwrap();

        assert_eq!(
            updated,
            "APP_NAME=Laravel\nVITE_REVERB_HOST=\"${REVERB_HOST}\"\n\nVITE_REVERB_APP_KEY=\"${REVERB_APP_KEY}\"\nVITE_REVERB_PORT=\"${REVERB_PORT}\"\nVITE_REVERB_SCHEME=\"${REVERB_SCHEME}\"\n"
        );
        assert_eq!(with_reverb_variables(&updated), None);
    }

    #[test]
    fn the_csrf_meta_tag_goes_before_the_head_closes() {
        let layout = "<html>\n    <head>\n        <title>App</title>\n    </head>\n</html>\n";

        assert_eq!(
            with_csrf_meta(layout),
            Ok(Some(format!(
                "<html>\n    <head>\n        <title>App</title>\n        {CSRF_META}\n    </head>\n</html>\n"
            )))
        );
        assert_eq!(with_csrf_meta(&format!("<head>{CSRF_META}</head>")), Ok(None));
        assert_eq!(
            with_csrf_meta("<head><title>App</title></head>"),
            Ok(Some(format!("<head><title>App</title>{CSRF_META}</head>")))
        );
        assert_eq!(with_csrf_meta("<body></body>"), Err(()));
    }

    #[test]
    fn modules_come_from_import_lines() {
        assert_eq!(module(TURBO_IMPORT), "@hotwired/turbo");
        assert_eq!(module(ECHO_IMPORT), "./echo");
    }
}
