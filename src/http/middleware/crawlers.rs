use laravel::http::{Next, header, middleware};
use laravel::prelude::*;

/// User agent tokens of crawlers that ignore robots.txt. Meta's AI crawler walked filter query
/// strings around the clock without ever fetching it.
const IGNORE_ROBOTS: &[&str] = &["meta-externalagent"];

/// robots.txt stays open, so a crawler that starts reading it learns why it's turned away.
#[middleware]
pub async fn block_crawlers(request: Request, next: Next) -> Response {
    let blocked = request.path() != "/robots.txt"
        && request
            .header(header::USER_AGENT)
            .is_some_and(|agent| IGNORE_ROBOTS.iter().any(|token| agent.contains(token)));

    if blocked {
        return Response::default().with_status(StatusCode::FORBIDDEN);
    }

    next.run(request).await
}
