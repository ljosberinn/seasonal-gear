use laravel::prelude::*;

/// A temporary redirect, so "/" can later become a game version picker without browsers having cached the move.
/// On Vercel, `redirects` in vercel.json answers it before the request reaches the container; keep the two in step.
pub async fn show(request: Request) -> Redirect {
    let query = request
        .uri()
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();

    Redirect::to(laravel::url::to(&format!("/retail{query}")))
}
