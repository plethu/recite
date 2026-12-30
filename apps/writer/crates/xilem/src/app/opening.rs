//! The native project worker runs shell jobs: cold loads, folder choice, creation and activation.
use super::App;
use recite_writer_app::shell::opening::loading::load;
pub(crate) use recite_writer_app::shell::opening::*;
#[cfg(target_os = "linux")]
use recite_writer_session::activation::ActivationInbox;
use std::sync::{Arc, mpsc};
use tokio::{sync::mpsc::UnboundedReceiver, task::JoinHandle};
use xilem::{
    ViewCtx,
    core::{MessageProxy, NoElement, View},
};

pub(super) fn worker() -> impl View<App, (), ViewCtx, Element = NoElement> {
    xilem::views::worker(
        serve,
        |app: &mut App, sender| app.connect_project_worker(sender),
        |app: &mut App, output| app.accept_project_output(output),
    )
}
async fn serve(proxy: MessageProxy<Output>, mut jobs: UnboundedReceiver<Job>) {
    let mut interval = tokio::time::interval(std::time::Duration::from_millis(30));
    let mut worker = Worker {
        proxy,
        previous_open: None,
        #[cfg(target_os = "linux")]
        inbox: None,
    };
    // Keep the arms to calls: rustfmt does not format inside `select!`.
    loop {
        tokio::select! {
            job = jobs.recv() => match job {
                Some(job) => worker.run(job).await,
                None => break,
            },
            _ = interval.tick() => {
                if !worker.forward_activation() {
                    break;
                }
            }
        }
    }
}

struct Worker {
    proxy: MessageProxy<Output>,
    previous_open: Option<JoinHandle<()>>,
    #[cfg(target_os = "linux")]
    inbox: Option<ActivationInbox>,
}

impl Worker {
    async fn run(&mut self, job: Job) {
        match job {
            #[cfg(target_os = "linux")]
            Job::Listen(next) => self.inbox = Some(next),
            Job::Open(request) => {
                let previous = self.previous_open.take();
                self.previous_open = Some(tokio::spawn(open_after(
                    previous,
                    self.proxy.clone(),
                    request,
                )));
            }
            Job::Browse => {
                let selected = rfd::AsyncFileDialog::new()
                    .set_title("Choose project folder")
                    .pick_folder()
                    .await;
                let _ = self
                    .proxy
                    .message(Output::Chosen(selected.map(|file| file.path().to_owned())));
            }
            Job::ChooseConversionInput(choice) => {
                use recite_writer_app::shell::conversion::Choice;
                let dialog = rfd::AsyncFileDialog::new().set_title("Choose conversion source");
                let selected = match choice {
                    Choice::File => dialog.pick_file().await,
                    Choice::Folder => dialog.pick_folder().await,
                };
                let _ = self.proxy.message(Output::ConversionInput(
                    selected.map(|file| file.path().to_owned()),
                ));
            }
            Job::Convert(job) => {
                let proxy = self.proxy.clone();
                tokio::spawn(async move {
                    let _ = proxy.message(Output::ConversionFinished(job.run().await));
                });
            }
            Job::Create { path, name } => {
                let proxy = self.proxy.clone();
                tokio::task::spawn_blocking(move || {
                    let result = create_starter_project(&path, &name)
                        .map(|_| path)
                        .map_err(|error| error.to_string());
                    let _ = proxy.message(Output::Created(result));
                });
            }
        }
    }

    /// Forwards a pending activation; false once the app has gone away.
    fn forward_activation(&self) -> bool {
        #[cfg(target_os = "linux")]
        if let Some(request) = self.inbox.as_ref().and_then(ActivationInbox::try_next) {
            return self
                .proxy
                .message(Output::Activation(Box::new(request)))
                .is_ok();
        }
        true
    }
}

/// "New project…" gives the starter's first line a freshly drawn ID.
#[allow(
    clippy::disallowed_methods,
    reason = "fresh IDs are random so branches inserting at the same place do not collide"
)]
fn create_starter_project(
    folder: &std::path::Path,
    name: &str,
) -> Result<std::path::PathBuf, recite_config::StarterProjectError> {
    recite_config::create_starter_project(
        folder,
        name,
        &mut recite_core::StableIdGenerator::from_system(),
    )
}

async fn open_after(
    previous: Option<JoinHandle<()>>,
    proxy: MessageProxy<Output>,
    request: Arc<Request>,
) {
    // Reopening waits for the previous owner's recovery lease to retire.
    // Await outside serve's loop so activation keeps receiving replies.
    if let Some(previous) = previous {
        let _ = previous.await;
    }
    let _ = tokio::task::spawn_blocking(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| load(&request)))
            .unwrap_or_else(|_| {
                Err("Project loading stopped unexpectedly. Reopen the project to retry.".into())
            });
        let (retire, retired) = mpsc::sync_channel(1);
        if proxy
            .message(Output::Opened(Opened {
                request,
                result,
                retire,
            }))
            .is_ok()
        {
            drop(retired.recv());
        }
    })
    .await;
}

#[cfg(test)]
mod tests;
