//! Plugins (P9.1) end to end against a real R (skipped with a note when none
//! is found): a text file for `stats::mad` becomes a dialog, the code it writes
//! runs as a menu command, and the value R gives back is `mad()`'s own, on a
//! column whose name needs backticks.

use std::time::{Duration, Instant};

use rcraft_catalog::plugin::PluginSpec;
use rcraft_engine::{Engine, Item, Outcome, Source};
use rcraft_rcodegen::dialog::{ColumnInfo, Context, Dialog, Style, VarKind};
use rcraft_rhost::{find_installs, Env, SessionConfig};

/// A plugin as a person would write it: no Rust, a menu entry for `stats::mad`.
const MAD: &str = r#"menu = "Statistics > My tools > Median absolute deviation"
about = "The median absolute deviation of one variable, with stats::mad"
needs = ["stats"]
code = "{out} <- stats::mad({data}[[{x_name:string}]], constant = {k})\nprint({out})"

[[widget]]
kind = "variable"
name = "x_name"
label = "Variable"
filter = "numeric"

[[widget]]
kind = "number"
name = "k"
label = "Scale constant"
default = 1.4826

[[widget]]
kind = "output"
name = "out"
label = "Put the value in"
default = "spread"
"#;

fn engine() -> Option<Engine> {
    let install = find_installs(&Env::from_process())
        .into_iter()
        .find(|i| i.is_supported());
    let Some(install) = install else {
        eprintln!("skipped: no supported R on this machine");
        return None;
    };
    Engine::start(SessionConfig::new(install)).ok()
}

fn run(e: &mut Engine, source: Source, code: &str) -> (Outcome, String) {
    let id = e.submit(source, code);
    assert!(id.is_ok(), "{id:?}");
    let id = id.unwrap_or_default();
    let limit = Instant::now() + Duration::from_secs(120);
    loop {
        e.poll(Duration::from_millis(50));
        if !e.is_working() {
            break;
        }
        assert!(Instant::now() < limit, "the engine did not settle");
    }
    let outcome = e
        .history()
        .entries()
        .last()
        .and_then(|h| h.outcome)
        .unwrap_or(Outcome::Error);
    let text = e
        .results()
        .blocks()
        .iter()
        .find(|b| b.command == id)
        .map(|b| {
            b.items
                .iter()
                .map(|i| match i {
                    Item::Text { text, .. } => text.clone(),
                    Item::Error { message, .. } => format!("error: {message}\n"),
                    _ => String::new(),
                })
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    (outcome, text)
}

#[test]
fn a_plugin_menu_runs_in_r() {
    let Some(mut e) = engine() else {
        return;
    };
    let spec = PluginSpec::parse("mad.toml", MAD).expect("the plugin file is right");
    let (outcome, _) = run(
        &mut e,
        Source::Typed,
        "d <- data.frame(`my value` = c(2, 4, 4, 4, 5, 5, 7, 9), town = letters[1:8], \
         check.names = FALSE)",
    );
    assert_eq!(outcome, Outcome::Ok);

    let ctx = Context {
        dataset: "d".into(),
        frames: Vec::new(),
        columns: vec![
            ColumnInfo {
                name: "my value".into(),
                kind: VarKind::Number,
            },
            ColumnInfo {
                name: "town".into(),
                kind: VarKind::Text,
            },
        ],
    };
    let mut values = spec.defaults(&ctx);
    // the filter keeps text variables out of the list
    let offered: Vec<&str> = spec
        .choices(&spec.widgets()[0], &ctx)
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(offered, ["my value"]);
    assert!(spec.generate(&ctx, &values, Style::Base).is_err());
    values.set_text("x_name", "my value");
    values.set_text("out", "the spread");
    let code = spec
        .generate(&ctx, &values, Style::Base)
        .expect("every choice is made");
    assert_eq!(
        code,
        "`the spread` <- stats::mad(d[[\"my value\"]], constant = 1.4826)\nprint(`the spread`)"
    );

    // it runs as a menu command, the way the window runs it
    let (outcome, text) = run(&mut e, Source::Menu(spec.menu().to_string()), &code);
    assert_eq!(outcome, Outcome::Ok, "{text}");
    assert!(text.contains("0.7413"), "{text}");
    assert_eq!(
        e.history().entries().last().map(|h| h.source.clone()),
        Some(Source::Menu(
            "Statistics > My tools > Median absolute deviation".into()
        ))
    );

    // and the value is mad()'s own
    let (outcome, text) = run(
        &mut e,
        Source::Typed,
        "cat(identical(`the spread`, stats::mad(d[['my value']])))",
    );
    assert_eq!(outcome, Outcome::Ok, "{text}");
    assert_eq!(text.trim(), "TRUE");
    // a package the plugin needs is one R has
    let (outcome, text) = run(
        &mut e,
        Source::Typed,
        &rcraft_rcodegen::missing_packages_code(&spec.packages(Style::Base)),
    );
    assert_eq!(outcome, Outcome::Ok, "{text}");
}
