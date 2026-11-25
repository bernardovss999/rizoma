
pub fn is_supported_image_mime_type(mime_type: &str) -> bool {
    matches!(
        mime_type.to_ascii_lowercase().as_str(),
        "image/gif" | "image/jpeg" | "image/png" | "image/webp"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

}
