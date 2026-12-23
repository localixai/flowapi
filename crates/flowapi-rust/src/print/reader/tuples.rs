//! What reads an array of a fixed length, printed when a type holds one (these lines left out),
//! never compiled here.

/// The next item of an array that has one more.
fn next<T: Read>(items: &mut dyn HeldItems) -> Result<T, serde_json::Error> {
    let mut read = None;
    items.item(&mut |held| {
        read = Some(T::read(held)?);
        Ok(())
    })?;
    read.ok_or_else(|| serde::de::Error::custom("the array is too short"))
}

/// The end of an array.
fn end(items: &mut dyn HeldItems) -> Result<(), serde_json::Error> {
    if items.item(&mut skip)? {
        return Err(serde::de::Error::custom("the array is too long"));
    }
    Ok(())
}

macro_rules! tuples {
    ($($($name:ident)+;)+) => {
        $(impl<$($name: Read),+> Read for ($($name,)+) {
            fn read(held: Held<'_>) -> Result<Self, serde_json::Error> {
                let Held::Array(items) = held else {
                    return Err(held.refused("an array"));
                };
                let all = ($(next::<$name>(items)?,)+);
                end(items)?;
                Ok(all)
            }
        })+
    };
}

tuples! {
    A;
    A B;
    A B C;
    A B C D;
    A B C D E;
    A B C D E F;
    A B C D E F G;
    A B C D E F G H;
    A B C D E F G H I;
    A B C D E F G H I J;
    A B C D E F G H I J K;
    A B C D E F G H I J K L;
    A B C D E F G H I J K L M;
    A B C D E F G H I J K L M N;
    A B C D E F G H I J K L M N O;
    A B C D E F G H I J K L M N O P;
}
