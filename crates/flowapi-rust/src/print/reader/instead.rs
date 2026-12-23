//! What stands in the place of a value the type refused: printed when a field has a default to be
//! read as (these lines left out), never compiled here.

/// The value a field is read as in place of one it refuses, given as JSON.
fn instead<T: Read>(json: &str) -> Result<T, serde_json::Error> {
    read(&mut serde_json::Deserializer::from_str(json))
}
