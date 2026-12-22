use super::*;

const SCENE: &str = r##"
format = 1
name = "Test"
fps = 24
background = "#101820"
[parallax]
shift = 0.1
duration = 1.0
easing = "linear"

[[layer]]
kind = "gradient"
colors = ["#000000", "#ffffff"]

[[layer]]
kind = "orb"
id = "glow"
x = 0.3
depth = 2.0
color = "#ff000080"
[[layer.motion]]
property = "y"
amplitude = 0.1
period = 4
[[layer.motion]]
property = "opacity"
on = "sleep"
from = 1
to = 0.2
duration = 2
hold = true
[[layer.motion]]
property = "opacity"
on = "wake"
from = 0.2
to = 1
duration = 1

[[layer]]
kind = "text"
text = "It is {time:%H:%M} — {{cpu}} {cpu}%"
"##;

fn evaluate_at(scene: &Scene, runtime: &Runtime, t: f64) -> Evaluated {
    evaluate(scene, runtime, t, 1.6)
}

fn scene() -> Scene {
    Scene::parse(SCENE).expect("valid scene fixture")
}

#[test]
fn rejects_unknown_fields_bad_values_and_escaping_images() {
    for (edit, needle) in [
        (
            SCENE.replace("fps = 24", "fps = 24\nspeed = 2"),
            "unknown field",
        ),
        (SCENE.replace("format = 1", "format = 2"), "format"),
        (SCENE.replace("#ff000080", "red"), "colour"),
        (SCENE.replace("period = 4", "period = 0"), "period"),
        (
            SCENE.replace("kind = \"orb\"", "kind = \"video\""),
            "unknown layer kind",
        ),
        (SCENE.replace("{cpu}%", "{gpu}%"), "unknown variable"),
        (
            SCENE.replace("kind = \"orb\"", "kind = \"image\"\nsource = \"../x.png\""),
            "relative .png",
        ),
    ] {
        let error = Scene::parse(&edit).unwrap_err();
        assert!(error.contains(needle), "{error}");
    }
}

#[test]
fn loops_are_additive_and_pausing_freezes_them() {
    let scene = scene();
    let mut runtime = Runtime::new(0.0);
    let at = |runtime: &Runtime, t| evaluate(&scene, runtime, t, 1.6).layers[1].props.y;
    assert!((at(&runtime, 1.0) - 0.6).abs() < 1e-5);
    assert!((at(&runtime, 3.0) - 0.4).abs() < 1e-5);
    runtime.pause_loops(1.0);
    assert!((at(&runtime, 3.0) - 0.6).abs() < 1e-5);
    assert!(!evaluate_at(&scene, &runtime, 3.0).looping);
    runtime.resume_loops(5.0);
    assert!((at(&runtime, 5.0) - 0.6).abs() < 1e-5);
    assert!((at(&runtime, 7.0) - 0.4).abs() < 1e-5);
}

#[test]
fn event_transitions_hold_and_the_latest_trigger_wins() {
    let scene = scene();
    let mut runtime = Runtime::new(0.0);
    let opacity = |runtime: &Runtime, t| evaluate(&scene, runtime, t, 1.6).layers[1].props.opacity;
    assert_eq!(opacity(&runtime, 1.0), 1.0);
    runtime.fire(Trigger::Sleep, 10.0);
    assert!((opacity(&runtime, 11.0) - 0.3).abs() < 1e-5);
    assert!(evaluate_at(&scene, &runtime, 11.0).transitioning);
    assert!((opacity(&runtime, 20.0) - 0.2).abs() < 1e-5);
    assert!(!evaluate_at(&scene, &runtime, 20.0).transitioning);
    runtime.fire(Trigger::Wake, 30.0);
    assert!((opacity(&runtime, 30.0) - 0.2).abs() < 1e-5);
    assert_eq!(opacity(&runtime, 40.0), 1.0);
}

#[test]
fn templates_render_escape_braces_and_report_cadence() {
    let template = Template::parse("It is {time:%H:%M} — {{cpu}} {cpu}%").unwrap();
    let text = template.render(|name, arg| {
        format!(
            "<{name}{}>",
            arg.map(|a| format!(":{a}")).unwrap_or_default()
        )
    });
    assert_eq!(text, "It is <time:%H:%M> — {cpu} <cpu>%");
    assert_eq!(template.cadence(), Cadence::TwoSeconds);
    assert_eq!(
        Template::parse("{time:%H:%M:%S}").unwrap().cadence(),
        Cadence::Second
    );
    assert_eq!(
        Template::parse("{date}").unwrap().cadence(),
        Cadence::Minute
    );
    assert_eq!(
        Template::parse("hello {host}").unwrap().cadence(),
        Cadence::Never
    );
    assert!(Template::parse("{var:now_playing}").is_ok());
    assert!(Template::parse("{var:../x}").is_err());
    assert!(Template::parse("{time").is_err());
}

#[test]
fn wallpaper_roles_are_explicit_or_inferred_and_filter_independently() {
    let scene = Scene::parse(
        r##"format=1
name="Roles"
[[layer]]
kind="text"
text="{time:%H:%M}"
[[layer]]
kind="text"
text="{date:%A}"
[[layer]]
kind="solid"
role="clock"
[[layer]]
kind="solid"
"##,
    )
    .unwrap();
    assert_eq!(
        scene.layers.iter().map(|l| l.role).collect::<Vec<_>>(),
        vec![
            LayerRole::Clock,
            LayerRole::Date,
            LayerRole::Clock,
            LayerRole::Decoration
        ]
    );
    assert_eq!(
        scene
            .layers
            .iter()
            .filter(|l| !l.role.hidden(true, false))
            .count(),
        2
    );
    assert_eq!(
        scene
            .layers
            .iter()
            .filter(|l| !l.role.hidden(false, true))
            .count(),
        3
    );
    assert_eq!(
        scene
            .layers
            .iter()
            .filter(|l| !l.role.hidden(true, true))
            .count(),
        1
    );
    assert!(
        Scene::parse("format=1\nname='Bad'\n[[layer]]\nkind='solid'\nrole='executable'").is_err()
    );
    assert!(
        Scene::parse("format=1\nname='Bad'\n[[layer]]\nkind='text'\ntext='Hi'\nfont='/etc/shadow'")
            .is_err()
    );
}
