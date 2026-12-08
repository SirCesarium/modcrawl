//! Command-line entry point for `modcrawl`.

use std::io::ErrorKind;
use std::panic;
use std::process;

use miette::Result as MietteResult;
use modcrawl::cmd;
use modcrawl::error::Error;

fn main() -> MietteResult<()> {
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let is_broken_pipe = if let Some(s) = info.payload().downcast_ref::<&str>() {
            s.contains("Broken pipe")
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.contains("Broken pipe")
        } else {
            false
        };
        if is_broken_pipe {
            process::exit(0);
        }
        default_hook(info);
    }));

    match cmd::run() {
        Ok(()) => Ok(()),
        Err(Error::Io(ref e)) if e.kind() == ErrorKind::BrokenPipe => Ok(()),
        Err(Error::Usage(msg)) => {
            eprintln!("error: {msg}");
            process::exit(2);
        }
        Err(Error::Failed) => {
            process::exit(1);
        }
        Err(e) => Err(e.into()),
    }
}
