//! The finished program, started like the host starts it, with settings that are not complete.

use std::process::{Command, Output};

const REQUIRED: [(&str, &str); 7] = [
    (
        "DATABASE_URL",
        "postgres://booking_app:made-up-1@127.0.0.1:9/x",
    ),
    ("PUBLIC_URL", "https://courts.example"),
    ("SECRET_KEY", "made-up-2"),
    ("RESEND_API_KEY", "made-up-3"),
    ("RESEND_WEBHOOK_SECRET", "made-up-4"),
    ("MAIL_FROM", "courts@example.com"),
    ("METRICS_TOKEN", "made-up-5"),
];

fn start(settings: &[(&str, &str)]) -> (Output, String) {
    let done = Command::new(env!("CARGO_BIN_EXE_pickleball-booking"))
        .arg("serve")
        .env_clear()
        .envs(settings.iter().copied())
        .output()
        .expect("the program runs");
    let said = [done.stdout.as_slice(), &done.stderr].concat();
    let said = String::from_utf8_lossy(&said).into_owned();
    (done, said)
}

#[test]
fn configuration_without_a_required_setting_the_program_stops_and_names_it() {
    for (missing, _) in REQUIRED {
        let others = REQUIRED.iter().filter(|(name, _)| *name != missing);
        let others: Vec<_> = others.copied().collect();
        for given in [others.clone(), [others, vec![(missing, "")]].concat()] {
            let (done, said) = start(&given);
            assert!(!done.status.success(), "started without {missing}");
            assert!(said.contains(&format!("<{missing}>")), "{missing}: {said}");
            assert!(!said.contains("made-up"), "a secret is printed: {said}");
        }
    }
    let (_, said) = start(&[]);
    for (missing, _) in REQUIRED {
        assert!(said.contains(&format!("<{missing}>")), "{missing}: {said}");
    }
    let test_copy = [REQUIRED.as_slice(), &[("TEST_COPY", "true")]].concat();
    let (done, said) = start(&test_copy);
    assert!(!done.status.success());
    assert!(said.contains("<MAIL_ONLY_TO>"), "{said}");
}
