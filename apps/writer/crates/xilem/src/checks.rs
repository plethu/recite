//! Native glue over `recite_writer_app::checks`: each check runs on its own worker, one at a time.
use super::Writer;
use recite_writer_app::checks::{
    SaveImpactChecked, SaveImpactRequest, TranslationRequest, TranslationsChecked,
};
use recite_writer_session::checks::{ImpactAnalyzer, TranslationChecker};
use tokio::sync::mpsc::UnboundedReceiver;
use xilem::{
    ViewCtx,
    core::{MessageProxy, NoElement, View},
};

pub(crate) fn translations() -> impl View<Writer, (), ViewCtx, Element = NoElement> {
    xilem::view::worker(
        |proxy, requests| {
            serve(
                proxy,
                requests,
                |request: TranslationRequest, checker: &mut TranslationChecker| {
                    request.compare(checker)
                },
            )
        },
        |writer: &mut Writer, sender| {
            writer.translations.sender = Some(sender);
            writer.check_project_if_needed();
        },
        |writer: &mut Writer, checked: TranslationsChecked| writer.accept_translations(checked),
    )
}

pub(crate) fn save_impact() -> impl View<Writer, (), ViewCtx, Element = NoElement> {
    xilem::view::worker(
        |proxy, requests| {
            serve(
                proxy,
                requests,
                |request: SaveImpactRequest, analyzer: &mut ImpactAnalyzer| {
                    request.execute(analyzer)
                },
            )
        },
        |writer: &mut Writer, sender| {
            writer.save_impact.sender = Some(sender);
            writer.check_project_if_needed();
        },
        |writer: &mut Writer, checked: SaveImpactChecked| writer.accept_save_impact(checked),
    )
}

/// Answer the newest request with `check`, which keeps `S` between them. A check that panics
/// answers nothing and starts afresh.
async fn serve<Q, A, S>(
    proxy: MessageProxy<A>,
    mut requests: UnboundedReceiver<Q>,
    check: fn(Q, &mut S) -> A,
) where
    Q: Send + 'static,
    A: std::fmt::Debug + Send + 'static,
    S: Default + Send + 'static,
{
    let mut kept = S::default();
    while let Some(mut request) = requests.recv().await {
        while let Ok(newer) = requests.try_recv() {
            request = newer;
        }
        let mut owned = std::mem::take(&mut kept);
        let finished = tokio::task::spawn_blocking(move || {
            let answer = check(request, &mut owned);
            (owned, answer)
        })
        .await;
        let Ok((owned, answer)) = finished else {
            continue;
        };
        kept = owned;
        if proxy.message(answer).is_err() {
            break;
        }
    }
}
