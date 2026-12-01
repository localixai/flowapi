//! The compiled schemas made smaller before they are printed, accepting exactly what they did:
//! checks that hold for every value they can be given are dropped (`trivial`), then schemas whose
//! functions would print the same, but for their names, are merged into one (`merge`). Both work
//! on the [`ir`](crate::ir) alone, so the printer never sees what they removed, and both are
//! deterministic: the same schemas give the same program (G4).

mod key;
mod merge;
mod trivial;

use crate::compile::Compiled;
use crate::ir::{Checks, Id};

/// The compiled schemas with the trivial checks dropped and the equal schemas merged.
pub(crate) fn reduce(compiled: Compiled) -> Compiled {
    merge::merge(trivial::trivial(compiled))
}

/// Every schema `c` holds moved to the one `to` gives for it, by index.
pub(crate) fn ids_mut(c: &mut Checks, to: &[Id]) {
    let mut f = |id: &mut Id| *id = to.get(id.index()).copied().unwrap_or(*id);
    c.all.iter_mut().for_each(&mut f);
    c.any.iter_mut().flatten().for_each(&mut f);
    c.one.iter_mut().flatten().for_each(&mut f);
    c.not.iter_mut().for_each(&mut f);
    if let Some(w) = &mut c.when {
        f(&mut w.test);
        w.then.iter_mut().for_each(&mut f);
        w.otherwise.iter_mut().for_each(&mut f);
    }
    c.dynamic.iter_mut().for_each(|d| f(&mut d.own));
    c.unevaluated_properties.iter_mut().for_each(&mut f);
    c.unevaluated_items.iter_mut().for_each(&mut f);
    let a = &mut c.array;
    a.prefix.iter_mut().for_each(&mut f);
    a.items.iter_mut().for_each(&mut f);
    a.contains.iter_mut().for_each(|x| f(&mut x.schema));
    let o = &mut c.object;
    o.properties.iter_mut().for_each(|p| f(&mut p.schema));
    o.patterns.iter_mut().for_each(|(_, id)| f(id));
    o.additional.iter_mut().for_each(&mut f);
    o.names.iter_mut().for_each(&mut f);
    o.dependent_schemas.iter_mut().for_each(|(_, id)| f(id));
}
