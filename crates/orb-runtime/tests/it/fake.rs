//! The fake sandbox other crates' tests use, through the trait.

use std::time::Duration;

use orb_runtime::fake::{FakeCommand, FakeSandbox};
use orb_runtime::{Mode, Output, RuntimeError, Sandbox, StartRequest, WriteStatus};

#[test]
fn scripted_commands_run_through_the_trait() {
    let fake = FakeSandbox::new(Mode::Sandboxed);
    fake.script("python3", FakeCommand::prints("1\n", 0));
    fake.script("server", FakeCommand::runs());
    let sandbox: &dyn Sandbox = &fake;

    let id = sandbox
        .start(StartRequest::new(["python3", "-c", "print(1)"]))
        .unwrap();
    let response = sandbox.read(id, 0, usize::MAX, Duration::ZERO).unwrap();
    assert_eq!(response.chunks[0].output, Output::Stdout(b"1\n".to_vec()));
    assert_eq!(response.exit.unwrap().code, Some(0));

    let server = sandbox.start(StartRequest::new(["server"])).unwrap();
    assert_eq!(
        sandbox.write(server, b"input").unwrap(),
        WriteStatus::Accepted
    );
    assert_eq!(fake.stdin(server), b"input");
    assert!(
        sandbox
            .read(server, 0, 10, Duration::ZERO)
            .unwrap()
            .exit
            .is_none()
    );
    sandbox.terminate(server).unwrap();
    assert!(
        sandbox
            .read(server, 0, 10, Duration::ZERO)
            .unwrap()
            .exit
            .unwrap()
            .terminated
    );

    assert!(matches!(
        sandbox.start(StartRequest::new(["rm"])),
        Err(RuntimeError::ProgramNotFound(_))
    ));
    assert_eq!(fake.started().len(), 2);
    assert_eq!(sandbox.programs().len(), 2);
}
