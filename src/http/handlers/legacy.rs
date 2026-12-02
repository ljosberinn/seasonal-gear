use laravel::prelude::*;

use crate::gear::classes::Class;

/// Retail pages lived at the root before game versions got their own prefix; shared links still point there.
pub async fn redirect_to_retail(request: Request) -> laravel::Result<Redirect> {
    let path = request.path().trim_end_matches('/');
    let mut segments = path.trim_start_matches('/').split('/');
    let first = segments.next().unwrap_or_default();
    let is_retail_page = (first == "statistics" || Class::find(first).is_some())
        && segments.all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        });

    if !is_retail_page {
        return Err(laravel::abort(404));
    }

    let query = request
        .uri()
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();

    Ok(Redirect::to(laravel::url::to(&format!("/retail{path}{query}"))).permanent())
}
