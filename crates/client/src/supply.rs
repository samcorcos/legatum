use crate::report::with_article;
use legatum_core::{improvements, resources::Resource};
/// TS `aWorks`: "a Mine", "an Oil Well", "Fishing Boats".
pub fn a_works(r: Resource) -> String {
    let name = improvements::name(improvements::kind_for(r), false);
    if name.ends_with('s') {
        name.into()
    } else {
        with_article(name)
    }
}
