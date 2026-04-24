use std::io::Seek as _;

use app_state::S3;
use axum::extract::State;
use axum_typed_multipart::{FieldData, TryFromMultipart};
use file_kernel::error::FileError;
use file_kernel::{ensure_image_reader, extract_extension, staging_dated_file_path};
use http::extract::valid_typed_multipart::ValidTypedMultipart;
use http::response::json_response::{JsonResponse, JsonResponseType};
use serde::Serialize;
use tempfile::NamedTempFile;
use utoipa::ToSchema;

#[derive(TryFromMultipart, ToSchema)]
pub(crate) struct UploadImageMultipart {
    #[form_data(limit = "2MiB")]
    #[schema(value_type = Vec<u8>, format = Binary)]
    pub image: FieldData<NamedTempFile>,
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct UploadImageResponse {
    pub path: String,
    pub url: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/files/images",
    operation_id = "file_upload_image",
    tag = "file",
    request_body(content_type = "multipart/form-data", content = UploadImageMultipart),
    responses((status = 200, body = JsonResponse<UploadImageResponse>)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument(skip(multipart))]
pub(crate) async fn handler(
    State(s3): State<S3>,
    ValidTypedMultipart(multipart): ValidTypedMultipart<UploadImageMultipart>,
) -> JsonResponseType<UploadImageResponse> {
    let response = execute(s3, multipart).await?;
    JsonResponse::ok(response)
}

async fn execute(
    s3: S3,
    multipart: UploadImageMultipart,
) -> rootcause::Result<UploadImageResponse> {
    let UploadImageMultipart { image } = multipart;
    let Some(file_name) = image.metadata.file_name else {
        return Err(FileError::FileNameMissing)?;
    };
    let mut file = image.contents;
    ensure_image_reader(&mut file)?;
    file.rewind()?;
    let extension = extract_extension(&file_name)?;
    let path = staging_dated_file_path(&extension);
    s3.write(&path, &file).await?;
    let url = s3.fill_public_url(&path).to_string();
    Ok(UploadImageResponse { path, url })
}
