mod common;

use std::path::Path;

use common::project::Project;
use laravel::process;
use laravel::testing::prelude::*;

fn shipped(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

#[tokio::test]
async fn it_installs_turbo_and_echo() {
    let project = Project::skeleton();

    project
        .run("turbo:install", |processes, result| {
            result
                .assert_successful()
                .assert_error_output_contains("Turbo installed.");
            processes.assert_ran("npm install @hotwired/turbo laravel-echo pusher-js");
        })
        .await;

    assert_eq!(
        project.read("resources/js/elements/turbo-echo-stream-source.js"),
        shipped("resources/js/turbo-echo-stream-source.js")
    );
    assert_eq!(project.read("resources/js/echo.js"), shipped("resources/js/echo.js"));
    assert_eq!(
        project.read("resources/js/app.tsx"),
        "import '../css/app.css';\nimport { createApp } from './setup';\nimport '@hotwired/turbo'\nimport './echo'\nimport './elements/turbo-echo-stream-source'\n\ncreateApp();\n"
    );
    assert!(project.read("resources/views/app.html").contains(
        "        <title>App</title>\n        <meta name=\"csrf-token\" content=\"{{ csrf_token() }}\">\n    </head>"
    ));
    assert_eq!(
        project.read(".env"),
        "APP_NAME=Laravel\nREVERB_APP_KEY=key\n\nVITE_REVERB_APP_KEY=\"${REVERB_APP_KEY}\"\nVITE_REVERB_HOST=\"${REVERB_HOST}\"\nVITE_REVERB_PORT=\"${REVERB_PORT}\"\nVITE_REVERB_SCHEME=\"${REVERB_SCHEME}\"\n"
    );
    assert!(
        project
            .read(".env.example")
            .ends_with("VITE_REVERB_SCHEME=\"${REVERB_SCHEME}\"\n")
    );
    assert_eq!(project.read(".env.example").matches("VITE_REVERB_APP_KEY").count(), 1);
}

#[tokio::test]
async fn running_it_again_changes_nothing() {
    let project = Project::skeleton();
    project
        .run("turbo:install --no-install", |_, result| {
            result.assert_successful();
        })
        .await;
    let files = [
        "resources/js/app.tsx",
        "resources/views/app.html",
        ".env",
        ".env.example",
    ]
    .map(|file| project.read(file));

    project
        .run("turbo:install --no-install", |_, result| {
            result
                .assert_successful()
                .assert_error_output_contains("Skipped resources/js/elements/turbo-echo-stream-source.js")
                .assert_error_output_missing("already configures Echo");
        })
        .await;

    assert_eq!(
        [
            "resources/js/app.tsx",
            "resources/views/app.html",
            ".env",
            ".env.example"
        ]
        .map(|file| project.read(file)),
        files
    );
}

#[tokio::test]
async fn it_can_leave_out_broadcasting() {
    let project = Project::skeleton();

    project
        .run("turbo:install --without-broadcasting", |processes, result| {
            result.assert_successful();
            processes.assert_ran("npm install @hotwired/turbo");
        })
        .await;

    assert!(!project.has("resources/js/echo.js"));
    assert!(project.has("resources/js/elements/turbo-echo-stream-source.js"));
    assert!(!project.read("resources/js/app.tsx").contains("./echo"));
    assert_eq!(project.read(".env"), "APP_NAME=Laravel\nREVERB_APP_KEY=key\n");
}

#[tokio::test]
async fn it_leaves_an_existing_echo_setup_alone() {
    let project = Project::skeleton();
    project.write(
        "resources/js/app.tsx",
        "import { configureEcho } from '@laravel/echo-react';\n\nconfigureEcho({ broadcaster: 'reverb' });\n",
    );

    project
        .run("turbo:install --no-install --force", |_, result| {
            result
                .assert_successful()
                .assert_error_output_contains("already configures Echo");
        })
        .await;

    assert!(!project.has("resources/js/echo.js"));
    assert!(!project.read("resources/js/app.tsx").contains("./echo"));
    assert!(
        project
            .read("resources/js/app.tsx")
            .contains("import './elements/turbo-echo-stream-source'")
    );
}

#[tokio::test]
async fn it_keeps_a_changed_element_unless_forced() {
    let project = Project::skeleton();
    project.write("resources/js/elements/turbo-echo-stream-source.js", "// changed\n");

    project
        .run("turbo:install --no-install", |_, result| {
            result.assert_successful();
        })
        .await;
    assert_eq!(
        project.read("resources/js/elements/turbo-echo-stream-source.js"),
        "// changed\n"
    );

    project
        .run("turbo:install --no-install --force", |_, result| {
            result.assert_successful();
        })
        .await;
    assert_eq!(
        project.read("resources/js/elements/turbo-echo-stream-source.js"),
        shipped("resources/js/turbo-echo-stream-source.js")
    );
}

#[tokio::test]
async fn it_uses_the_lockfiles_package_manager() {
    let project = Project::skeleton();
    project.write("pnpm-lock.yaml", "");

    project
        .run("turbo:install", |processes, result| {
            result.assert_successful();
            processes.assert_ran("pnpm add @hotwired/turbo laravel-echo pusher-js");
        })
        .await;
}

#[tokio::test]
async fn it_can_skip_installing_packages() {
    let project = Project::skeleton();

    project
        .run("turbo:install --no-install", |processes, result| {
            result.assert_successful();
            processes.assert_nothing_ran();
        })
        .await;
}

#[tokio::test]
async fn it_fails_without_an_entry_file() {
    let project = Project::new();

    project
        .run("turbo:install", |processes, result| {
            result
                .assert_failed()
                .assert_error_output_contains("Couldn't find resources/js/app.ts")
                .assert_error_output_contains("import '@hotwired/turbo'");
            processes.assert_nothing_ran();
        })
        .await;

    assert!(!project.has("resources/js/elements/turbo-echo-stream-source.js"));
}

#[tokio::test]
async fn it_fails_when_the_package_manager_does() {
    let project = Project::skeleton();
    let app = project.app();

    app.scope(async || {
        let _processes = process::fake().with("npm *", process::result().exit_code(1));
        app.command("turbo:install")
            .await
            .assert_failed()
            .assert_error_output_contains("Run it yourself");
    })
    .await;
}

#[tokio::test]
async fn it_warns_without_a_layout() {
    let project = Project::skeleton();
    std::fs::remove_file(project.0.join("resources/views/app.html")).unwrap();

    project
        .run("turbo:install --no-install", |_, result| {
            result.assert_successful().assert_error_output_contains("csrf-token");
        })
        .await;
}

#[tokio::test]
async fn it_publishes_the_agent_skills() {
    let project = Project::skeleton();

    project
        .run("turbo:install --no-install", |_, result| {
            result.assert_successful();
        })
        .await;

    assert!(project.has(".agents/skills/turbo-basics/SKILL.md"));
}

#[tokio::test]
async fn it_can_leave_out_the_agent_skills() {
    let project = Project::skeleton();
    project.write("AGENTS.md", "# App\n");

    project
        .run("turbo:install --no-install --without-skills", |_, result| {
            result.assert_successful();
        })
        .await;

    assert!(!project.has(".agents"));
    assert_eq!(project.read("AGENTS.md"), "# App\n");
}
