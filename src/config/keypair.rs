use {
    super::utils::get_folder,
    crate::error::{Result, SemtexError},
    solana_sdk::{
        signature::read_keypair_file,
        signer::keypair::{write_keypair_file, Keypair},
    },
};

/// Looks for the specified keypair file, if `None` defaults to keypair in this program's config
/// else returns an error
pub fn get_keypair_file() -> Result<Keypair> {
    let file_path = get_folder()?.join("semtex.json");

    read_keypair_file(&file_path).map_err(|e| {
        SemtexError::InvalidPath(
            format!(
                "Could not read keypair file at {}: {}",
                file_path.display(),
                e
            )
            .to_string(),
        )
    })
}

pub fn create_keypair_file() -> Result<Keypair> {
    let keypair = Keypair::new();

    let file_path = get_folder()?.join("semtex.json");

    write_keypair_file(&keypair, &file_path).map_err(|e| {
        SemtexError::InvalidPath(format!(
            "Could not write keypair to {}: {}",
            file_path.display(),
            e
        ))
    })?;

    Ok(keypair)
}
