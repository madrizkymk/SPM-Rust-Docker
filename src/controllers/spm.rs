use axum::{
    body::Body,
    http::{header, HeaderValue, StatusCode},
};
use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path as FsPath;

use crate::models::{
    _entities::{pelapors, pengaduans, tindak_lanjuts, users},
    pengaduans as complaint_model,
    users::{ROLE_ADMIN, ROLE_BIDANG, ROLE_KETUA},
};

#[derive(Debug, Default, Deserialize, serde::Serialize)]
struct ComplaintForm {
    nama: String,
    no_hp: String,
    alamat: String,
    kategori: String,
    judul: String,
    deskripsi: String,
}

#[derive(Debug, Deserialize)]
struct StatusForm {
    nomor_pengaduan: String,
}

#[derive(Debug, Deserialize)]
struct LoginForm {
    email: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct VerifyForm {
    bidang_id: i64,
}

#[derive(Debug, Deserialize)]
struct RejectForm {
    catatan_admin: String,
}

#[derive(Debug, Deserialize)]
struct FollowUpForm {
    catatan: String,
    status: String,
}

#[derive(Debug, Deserialize, serde::Serialize, Default)]
struct ComplaintFilters {
    search: Option<String>,
    status: Option<String>,
    kategori: Option<String>,
}

#[derive(Debug, Deserialize, serde::Serialize, Default)]
struct ReportFilters {
    start_date: Option<String>,
    end_date: Option<String>,
    status: Option<String>,
    kategori: Option<String>,
}

fn forbidden() -> Response {
    (StatusCode::FORBIDDEN, "Forbidden").into_response()
}

fn role_home(role: &str) -> &'static str {
    match role {
        ROLE_ADMIN => "/admin/dashboard",
        ROLE_KETUA => "/ketua/dashboard",
        ROLE_BIDANG => "/bidang/dashboard",
        _ => "/",
    }
}

async fn count_status(ctx: &AppContext, status: &str) -> Result<u64> {
    Ok(pengaduans::Entity::find()
        .filter(pengaduans::Column::Status.eq(status))
        .count(&ctx.db)
        .await?)
}

async fn complaint_row(ctx: &AppContext, complaint: &pengaduans::Model) -> Result<Value> {
    let reporter = pelapors::Entity::find_by_id(complaint.pelapor_id)
        .one(&ctx.db)
        .await?;
    let bidang_name = match complaint.bidang_id {
        Some(id) => users::Entity::find_by_id(id)
            .one(&ctx.db)
            .await?
            .map(|user| user.name),
        None => None,
    };

    Ok(json!({
        "id": complaint.id,
        "no_pengaduan": complaint.no_pengaduan,
        "kategori": complaint.kategori,
        "judul": complaint.judul,
        "deskripsi": complaint.deskripsi,
        "status": complaint.status,
        "created_at": complaint.created_at.format("%Y-%m-%d %H:%M").to_string(),
        "catatan_admin": complaint.catatan_admin,
        "foto_url": complaint.foto.as_deref()
            .and_then(|path| path.rsplit('/').next())
            .map(|filename| format!("/pengaduan/foto/{filename}")),
        "pelapor_nama": reporter.as_ref().map(|value| value.nama.as_str()).unwrap_or(""),
        "pelapor_no_hp": reporter.as_ref().map(|value| value.no_hp.as_str()).unwrap_or(""),
        "pelapor_alamat": reporter.as_ref().map(|value| value.alamat.as_str()).unwrap_or(""),
        "bidang_nama": bidang_name.unwrap_or_default(),
    }))
}

async fn load_complaint_rows(
    ctx: &AppContext,
    filters: &ComplaintFilters,
    bidang_id: Option<i64>,
) -> Result<Vec<Value>> {
    let mut query = pengaduans::Entity::find()
        .order_by_desc(pengaduans::Column::CreatedAt)
        .limit(200);
    if let Some(id) = bidang_id {
        query = query.filter(pengaduans::Column::BidangId.eq(id));
    }
    if let Some(status) = filters
        .status
        .as_deref()
        .filter(|status| complaint_model::STATUSES.contains(status))
    {
        query = query.filter(pengaduans::Column::Status.eq(status));
    }
    if let Some(category) = filters
        .kategori
        .as_deref()
        .filter(|category| complaint_model::CATEGORIES.contains(category))
    {
        query = query.filter(pengaduans::Column::Kategori.eq(category));
    }

    let search = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase);
    let complaints = query.all(&ctx.db).await?;
    let mut rows = Vec::new();
    for complaint in complaints {
        let row = complaint_row(ctx, &complaint).await?;
        if search.as_ref().is_some_and(|term| {
            let number = row["no_pengaduan"].as_str().unwrap_or_default();
            let name = row["pelapor_nama"].as_str().unwrap_or_default();
            !number.to_lowercase().contains(term) && !name.to_lowercase().contains(term)
        }) {
            continue;
        }
        rows.push(row);
    }
    Ok(rows)
}

async fn filtered_complaint_rows(ctx: &AppContext, filters: &ReportFilters) -> Result<Vec<Value>> {
    let mut query = pengaduans::Entity::find().order_by_desc(pengaduans::Column::CreatedAt);
    if let Some(status) = filters
        .status
        .as_deref()
        .filter(|status| complaint_model::STATUSES.contains(status))
    {
        query = query.filter(pengaduans::Column::Status.eq(status));
    }
    if let Some(category) = filters
        .kategori
        .as_deref()
        .filter(|category| complaint_model::CATEGORIES.contains(category))
    {
        query = query.filter(pengaduans::Column::Kategori.eq(category));
    }

    let mut rows = Vec::new();
    for complaint in query.all(&ctx.db).await? {
        let row = complaint_row(ctx, &complaint).await?;
        let date = complaint.created_at.format("%Y-%m-%d").to_string();
        if filters
            .start_date
            .as_deref()
            .is_some_and(|start| date.as_str() < start)
            || filters
                .end_date
                .as_deref()
                .is_some_and(|end| date.as_str() > end)
        {
            continue;
        }
        rows.push(row);
    }
    Ok(rows)
}

async fn follow_up_rows(ctx: &AppContext, complaint_id: i64) -> Result<Vec<Value>> {
    let entries = tindak_lanjuts::Entity::find()
        .filter(tindak_lanjuts::Column::PengaduanId.eq(complaint_id))
        .order_by_desc(tindak_lanjuts::Column::CreatedAt)
        .all(&ctx.db)
        .await?;
    let mut rows = Vec::new();
    for entry in entries {
        let user_name = match entry.user_id {
            Some(id) => users::Entity::find_by_id(id)
                .one(&ctx.db)
                .await?
                .map(|user| user.name)
                .unwrap_or_default(),
            None => String::new(),
        };
        rows.push(json!({
            "catatan": entry.catatan,
            "status": entry.status,
            "user_name": user_name,
            "created_at": entry.created_at.format("%Y-%m-%d %H:%M").to_string(),
        }));
    }
    Ok(rows)
}

fn invalid_complaint_form(view: &TeraView, form: ComplaintForm, message: &str) -> Result<Response> {
    format::render()
        .status(StatusCode::UNPROCESSABLE_ENTITY)
        .view(
            view,
            "pengaduan/new.html",
            data!({
                "categories": complaint_model::CATEGORIES,
                "error": message,
                "form": form,
            }),
        )
}

fn photo_extension(content_type: &str, bytes: &[u8]) -> Option<&'static str> {
    match content_type {
        "image/jpeg" if bytes.starts_with(&[0xff, 0xd8, 0xff]) => Some("jpg"),
        "image/png" if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => Some("png"),
        _ => None,
    }
}

async fn render_status(ctx: &AppContext, view: &TeraView, number: &str) -> Result<Response> {
    match complaint_model::Model::find_by_number(&ctx.db, number).await {
        Ok(complaint) => {
            let row = complaint_row(ctx, &complaint).await?;
            let follow_ups = follow_up_rows(ctx, complaint.id).await?;
            format::render().view(
                view,
                "pengaduan/check.html",
                data!({
                    "complaint": row,
                    "follow_ups": follow_ups,
                    "number": number,
                }),
            )
        }
        Err(loco_rs::model::ModelError::EntityNotFound) => format::render().view(
            view,
            "pengaduan/check.html",
            data!({ "not_found": true, "number": number }),
        ),
        Err(error) => Err(error.into()),
    }
}

#[debug_handler]
async fn home(
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
) -> Result<Response> {
    let total = pengaduans::Entity::find().count(&ctx.db).await?;
    format::render().view(
        &view,
        "home/index.html",
        data!({
            "total_pengaduan": total,
            "total_selesai": count_status(&ctx, complaint_model::STATUS_SELESAI).await?,
            "total_diproses": count_status(&ctx, complaint_model::STATUS_DIPROSES).await?,
            "total_ditolak": count_status(&ctx, complaint_model::STATUS_DITOLAK).await?,
        }),
    )
}

#[debug_handler]
async fn complaint_form(ViewEngine(view): ViewEngine<TeraView>) -> Result<Response> {
    format::render().view(
        &view,
        "pengaduan/new.html",
        data!({
            "categories": complaint_model::CATEGORIES,
            "form": ComplaintForm::default(),
        }),
    )
}

#[debug_handler]
async fn submit_complaint(
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    mut multipart: Multipart,
) -> Result<Response> {
    let mut form = ComplaintForm {
        nama: String::new(),
        no_hp: String::new(),
        alamat: String::new(),
        kategori: String::new(),
        judul: String::new(),
        deskripsi: String::new(),
    };
    let mut photo = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| loco_rs::Error::BadRequest("Invalid multipart form".to_string()))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "foto" {
            let content_type = field.content_type().unwrap_or_default().to_string();
            let bytes = field
                .bytes()
                .await
                .map_err(|_| loco_rs::Error::BadRequest("Invalid multipart form".to_string()))?;
            if bytes.is_empty() {
                continue;
            }
            if bytes.len() > 2 * 1024 * 1024 {
                return invalid_complaint_form(&view, form, "Ukuran foto maksimal 2 MB.");
            }
            let Some(extension) = photo_extension(&content_type, &bytes) else {
                return invalid_complaint_form(
                    &view,
                    form,
                    "Foto harus berupa gambar JPG atau PNG yang valid.",
                );
            };
            if photo.is_some() {
                return invalid_complaint_form(&view, form, "Unggah hanya satu foto.");
            }
            photo = Some((extension, bytes));
            continue;
        }

        let value = field
            .text()
            .await
            .map_err(|_| loco_rs::Error::BadRequest("Invalid multipart form".to_string()))?;
        match name.as_str() {
            "nama" => form.nama = value,
            "no_hp" => form.no_hp = value,
            "alamat" => form.alamat = value,
            "kategori" => form.kategori = value,
            "judul" => form.judul = value,
            "deskripsi" => form.deskripsi = value,
            _ => {}
        }
    }

    let phone_is_valid = form.no_hp.chars().all(|character| {
        character.is_ascii_digit()
            || character.is_ascii_whitespace()
            || matches!(character, '+' | '-')
    });
    let valid = !form.nama.trim().is_empty()
        && form.nama.chars().count() <= 255
        && !form.alamat.trim().is_empty()
        && !form.judul.trim().is_empty()
        && form.judul.chars().count() <= 255
        && !form.deskripsi.trim().is_empty()
        && !form.no_hp.trim().is_empty()
        && form.no_hp.chars().count() <= 20
        && phone_is_valid
        && complaint_model::CATEGORIES.contains(&form.kategori.as_str());
    if !valid {
        return invalid_complaint_form(
            &view,
            form,
            "Periksa kembali data. Nomor HP hanya boleh berisi angka, spasi, +, dan -.",
        );
    }

    let foto_path = if let Some((extension, bytes)) = photo {
        let path = format!("pengaduan/{}.{}", Uuid::new_v4(), extension);
        ctx.storage.upload(FsPath::new(&path), &bytes).await?;
        Some(path)
    } else {
        None
    };
    let complaint_result = complaint_model::Model::create_public(
        &ctx.db,
        complaint_model::NewComplaint {
            nama: form.nama.trim(),
            no_hp: form.no_hp.trim(),
            alamat: form.alamat.trim(),
            kategori: &form.kategori,
            judul: form.judul.trim(),
            deskripsi: form.deskripsi.trim(),
            foto: foto_path.clone(),
        },
    )
    .await;
    let complaint = match complaint_result {
        Ok(complaint) => complaint,
        Err(error) => {
            if let Some(path) = foto_path {
                if let Err(cleanup_error) = ctx.storage.delete(FsPath::new(&path)).await {
                    tracing::error!(
                        %cleanup_error,
                        "failed to remove complaint photo after database insert failed"
                    );
                }
            }
            return Err(error.into());
        }
    };
    format::render().view(
        &view,
        "pengaduan/success.html",
        data!({ "number": complaint.no_pengaduan }),
    )
}

#[debug_handler]
async fn complaint_photo(
    State(ctx): State<AppContext>,
    Path(filename): Path<String>,
) -> Result<Response> {
    let stored_path = format!("pengaduan/{filename}");
    let complaint = pengaduans::Entity::find()
        .filter(pengaduans::Column::Foto.eq(stored_path))
        .one(&ctx.db)
        .await?
        .ok_or(loco_rs::Error::NotFound)?;
    let path = complaint.foto.ok_or(loco_rs::Error::NotFound)?;
    let content_type = if path.ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    let bytes = ctx.storage.download::<Vec<u8>>(FsPath::new(&path)).await?;
    let mut response = Body::from(bytes).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}

#[debug_handler]
async fn status_form(
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Response> {
    let Some(number) = params.get("nomor_pengaduan") else {
        return format::render().view(&view, "pengaduan/check.html", data!({}));
    };
    render_status(&ctx, &view, number).await
}

#[debug_handler]
async fn check_status(
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Form(form): Form<StatusForm>,
) -> Result<Response> {
    let number = form.nomor_pengaduan.trim();
    render_status(&ctx, &view, number).await
}

#[debug_handler]
async fn login_form(ViewEngine(view): ViewEngine<TeraView>) -> Result<Response> {
    format::render().view(&view, "auth/login.html", data!({}))
}

#[debug_handler]
async fn login(
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    session: Session,
    Form(form): Form<LoginForm>,
) -> Result<Response> {
    let user = match users::Model::find_by_email(&ctx.db, form.email.trim()).await {
        Ok(user) => user,
        Err(loco_rs::model::ModelError::EntityNotFound) => {
            return format::render().status(StatusCode::UNAUTHORIZED).view(
                &view,
                "auth/login.html",
                data!({ "error": "Email atau kata sandi tidak valid" }),
            );
        }
        Err(error) => return Err(error.into()),
    };
    if !user.verify_password(&form.password) {
        return format::render().status(StatusCode::UNAUTHORIZED).view(
            &view,
            "auth/login.html",
            data!({ "error": "Email atau kata sandi tidak valid" }),
        );
    }

    let response = format::redirect(role_home(&user.role))?;
    Ok((session.renew().set_user_id(user.pid.to_string()), response).into_response())
}

#[debug_handler]
async fn logout(State(_ctx): State<AppContext>, session: Session) -> Result<Response> {
    Ok((session.clear(), format::redirect("/")?).into_response())
}

#[debug_handler]
async fn dashboard_redirect(
    CurrentUser(user): CurrentUser<users::Model>,
    State(_ctx): State<AppContext>,
) -> Result<Response> {
    format::redirect(role_home(&user.role))
}

#[debug_handler]
async fn admin_dashboard(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
) -> Result<Response> {
    if user.role != ROLE_ADMIN {
        return Ok(forbidden());
    }
    let total = pengaduans::Entity::find().count(&ctx.db).await?;
    let mut stats = Vec::new();
    for status in complaint_model::STATUSES {
        stats.push(json!({
            "status": status,
            "total": count_status(&ctx, status).await?,
        }));
    }
    let complaints = load_complaint_rows(&ctx, &ComplaintFilters::default(), None)
        .await?
        .into_iter()
        .take(5)
        .collect::<Vec<_>>();
    format::render().view(
        &view,
        "dashboard/index.html",
        data!({
            "role": user.role,
            "title": "Dashboard Admin",
            "total": total,
            "stats": stats,
            "complaints": complaints,
            "navigation": "admin",
        }),
    )
}

#[debug_handler]
async fn bidang_dashboard(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
) -> Result<Response> {
    if user.role != ROLE_BIDANG {
        return Ok(forbidden());
    }
    let filters = ComplaintFilters::default();
    let complaints = load_complaint_rows(&ctx, &filters, Some(user.id)).await?;
    let total = complaints.len();
    let in_progress = complaints
        .iter()
        .filter(|row| row["status"] == complaint_model::STATUS_DIPROSES)
        .count();
    let finished = complaints
        .iter()
        .filter(|row| row["status"] == complaint_model::STATUS_SELESAI)
        .count();
    format::render().view(
        &view,
        "dashboard/index.html",
        data!({
            "role": user.role,
            "title": "Dashboard Bidang",
            "total": total,
            "stats": [
                {"status": "diproses", "total": in_progress},
                {"status": "selesai", "total": finished}
            ],
            "complaints": complaints.into_iter().take(5).collect::<Vec<_>>(),
            "navigation": "bidang",
        }),
    )
}

#[debug_handler]
async fn ketua_dashboard(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
) -> Result<Response> {
    if user.role != ROLE_KETUA {
        return Ok(forbidden());
    }
    let total = pengaduans::Entity::find().count(&ctx.db).await?;
    let mut stats = Vec::new();
    for status in complaint_model::STATUSES {
        stats.push(json!({
            "status": status,
            "total": count_status(&ctx, status).await?,
        }));
    }
    let fields = users::Entity::find()
        .filter(users::Column::Role.eq(ROLE_BIDANG))
        .order_by_asc(users::Column::Name)
        .all(&ctx.db)
        .await?;
    let mut field_stats = Vec::new();
    for field in fields {
        let assigned = pengaduans::Entity::find()
            .filter(pengaduans::Column::BidangId.eq(field.id))
            .count(&ctx.db)
            .await?;
        field_stats.push(json!({ "name": field.name, "total": assigned }));
    }
    format::render().view(
        &view,
        "dashboard/index.html",
        data!({
            "role": user.role,
            "title": "Dashboard Ketua",
            "total": total,
            "stats": stats,
            "field_stats": field_stats,
            "complaints": load_complaint_rows(&ctx, &ComplaintFilters::default(), None).await?.into_iter().take(5).collect::<Vec<_>>(),
            "navigation": "ketua",
        }),
    )
}

#[debug_handler]
async fn admin_complaints(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Query(filters): Query<ComplaintFilters>,
) -> Result<Response> {
    if user.role != ROLE_ADMIN {
        return Ok(forbidden());
    }
    let rows = load_complaint_rows(&ctx, &filters, None).await?;
    format::render().view(
        &view,
        "pengaduan/index.html",
        data!({
            "title": "Daftar Pengaduan",
            "complaints": rows,
            "filters": filters,
            "statuses": complaint_model::STATUSES,
            "navigation": "admin",
            "show_assignment": true,
            "show_category_filter": false,
        }),
    )
}

#[debug_handler]
async fn bidang_complaints(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Query(filters): Query<ComplaintFilters>,
) -> Result<Response> {
    if user.role != ROLE_BIDANG {
        return Ok(forbidden());
    }
    let rows = load_complaint_rows(&ctx, &filters, Some(user.id)).await?;
    format::render().view(
        &view,
        "pengaduan/index.html",
        data!({
            "title": "Pengaduan Bidang",
            "complaints": rows,
            "filters": filters,
            "statuses": complaint_model::STATUSES,
            "navigation": "bidang",
            "show_assignment": false,
            "show_category_filter": false,
        }),
    )
}

#[debug_handler]
async fn ketua_complaints(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Query(filters): Query<ComplaintFilters>,
) -> Result<Response> {
    if user.role != ROLE_KETUA {
        return Ok(forbidden());
    }
    let rows = load_complaint_rows(&ctx, &filters, None).await?;
    format::render().view(
        &view,
        "pengaduan/index.html",
        data!({
            "title": "Semua Pengaduan",
            "complaints": rows,
            "filters": filters,
            "statuses": complaint_model::STATUSES,
            "navigation": "ketua",
            "show_assignment": false,
            "show_category_filter": true,
            "categories": complaint_model::CATEGORIES,
        }),
    )
}

#[debug_handler]
async fn admin_show(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Path(id): Path<i64>,
) -> Result<Response> {
    if user.role != ROLE_ADMIN {
        return Ok(forbidden());
    }
    let complaint = pengaduans::Entity::find_by_id(id)
        .one(&ctx.db)
        .await?
        .ok_or(loco_rs::Error::NotFound)?;
    let fields = users::Entity::find()
        .filter(users::Column::Role.eq(ROLE_BIDANG))
        .order_by_asc(users::Column::Name)
        .all(&ctx.db)
        .await?
        .into_iter()
        .map(|field| json!({"id": field.id, "name": field.name}))
        .collect::<Vec<_>>();
    format::render().view(
        &view,
        "pengaduan/show.html",
        data!({
            "complaint": complaint_row(&ctx, &complaint).await?,
            "follow_ups": follow_up_rows(&ctx, id).await?,
            "fields": fields,
            "navigation": "admin",
            "can_verify": complaint.status == complaint_model::STATUS_DIKIRIM,
            "can_follow_up": false,
        }),
    )
}

#[debug_handler]
async fn bidang_show(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Path(id): Path<i64>,
) -> Result<Response> {
    if user.role != ROLE_BIDANG {
        return Ok(forbidden());
    }
    let complaint = pengaduans::Entity::find_by_id(id)
        .one(&ctx.db)
        .await?
        .ok_or(loco_rs::Error::NotFound)?;
    if complaint.bidang_id != Some(user.id) {
        return Ok(forbidden());
    }
    let can_follow_up = matches!(
        complaint.status.as_str(),
        complaint_model::STATUS_DIVERIFIKASI | complaint_model::STATUS_DIPROSES
    );
    format::render().view(
        &view,
        "pengaduan/show.html",
        data!({
            "complaint": complaint_row(&ctx, &complaint).await?,
            "follow_ups": follow_up_rows(&ctx, id).await?,
            "navigation": "bidang",
            "can_verify": false,
            "can_follow_up": can_follow_up,
        }),
    )
}

#[debug_handler]
async fn ketua_show(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Path(id): Path<i64>,
) -> Result<Response> {
    if user.role != ROLE_KETUA {
        return Ok(forbidden());
    }
    let complaint = pengaduans::Entity::find_by_id(id)
        .one(&ctx.db)
        .await?
        .ok_or(loco_rs::Error::NotFound)?;
    format::render().view(
        &view,
        "pengaduan/show.html",
        data!({
            "complaint": complaint_row(&ctx, &complaint).await?,
            "follow_ups": follow_up_rows(&ctx, id).await?,
            "navigation": "ketua",
            "can_verify": false,
            "can_follow_up": false,
        }),
    )
}

#[debug_handler]
async fn verify_complaint(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(form): Form<VerifyForm>,
) -> Result<Response> {
    if user.role != ROLE_ADMIN {
        return Ok(forbidden());
    }
    if users::Entity::find_by_id(form.bidang_id)
        .one(&ctx.db)
        .await?
        .is_none_or(|field| field.role != ROLE_BIDANG)
    {
        return bad_request("Penanggung jawab harus merupakan akun bidang");
    }
    let complaint = pengaduans::Entity::find_by_id(id)
        .one(&ctx.db)
        .await?
        .ok_or(loco_rs::Error::NotFound)?;
    complaint
        .into_active_model()
        .verify(&ctx.db, form.bidang_id, user.id)
        .await?;
    format::redirect(&format!("/admin/pengaduan/{id}"))
}

#[debug_handler]
async fn reject_complaint(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(form): Form<RejectForm>,
) -> Result<Response> {
    if user.role != ROLE_ADMIN {
        return Ok(forbidden());
    }
    let note = form.catatan_admin.trim();
    if note.is_empty() || note.chars().count() > 2000 {
        return bad_request("Catatan penolakan wajib diisi dan maksimal 2000 karakter");
    }
    let complaint = pengaduans::Entity::find_by_id(id)
        .one(&ctx.db)
        .await?
        .ok_or(loco_rs::Error::NotFound)?;
    complaint
        .into_active_model()
        .reject(&ctx.db, user.id, note.to_string())
        .await?;
    format::redirect(&format!("/admin/pengaduan/{id}"))
}

#[debug_handler]
async fn add_follow_up(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    Path(id): Path<i64>,
    Form(form): Form<FollowUpForm>,
) -> Result<Response> {
    if user.role != ROLE_BIDANG {
        return Ok(forbidden());
    }
    let complaint = pengaduans::Entity::find_by_id(id)
        .one(&ctx.db)
        .await?
        .ok_or(loco_rs::Error::NotFound)?;
    if complaint.bidang_id != Some(user.id) {
        return Ok(forbidden());
    }
    let note = form.catatan.trim();
    if note.is_empty() || note.chars().count() > 2000 {
        return bad_request("Catatan wajib diisi dan maksimal 2000 karakter");
    }
    complaint_model::ActiveModel::add_follow_up(
        &ctx.db,
        id,
        user.id,
        &form.status,
        note.to_string(),
    )
    .await?;
    format::redirect(&format!("/bidang/pengaduan/{id}"))
}

async fn report_page(
    ctx: &AppContext,
    view: &TeraView,
    user: &users::Model,
    filters: ReportFilters,
    printable: bool,
) -> Result<Response> {
    if user.role != ROLE_ADMIN && user.role != ROLE_KETUA {
        return Ok(forbidden());
    }
    let rows = filtered_complaint_rows(ctx, &filters).await?;
    let total = rows.len();
    let mut stats = Vec::new();
    for status in complaint_model::STATUSES {
        let count = rows.iter().filter(|row| row["status"] == status).count();
        stats.push(json!({"status": status, "total": count}));
    }
    let template = if printable {
        "reports/print.html"
    } else {
        "reports/index.html"
    };
    format::render().view(
        view,
        template,
        data!({
            "title": "Laporan Pengaduan",
            "complaints": rows,
            "total": total,
            "stats": stats,
            "filters": filters,
            "statuses": complaint_model::STATUSES,
            "categories": complaint_model::CATEGORIES,
            "navigation": user.role,
            "printable": printable,
        }),
    )
}

#[debug_handler]
async fn report_index(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Query(filters): Query<ReportFilters>,
) -> Result<Response> {
    report_page(&ctx, &view, &user, filters, false).await
}

#[debug_handler]
async fn report_print(
    CurrentUser(user): CurrentUser<users::Model>,
    State(ctx): State<AppContext>,
    ViewEngine(view): ViewEngine<TeraView>,
    Query(filters): Query<ReportFilters>,
) -> Result<Response> {
    report_page(&ctx, &view, &user, filters, true).await
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/", get(home))
        .add("/pengaduan", get(complaint_form))
        .add("/pengaduan", post(submit_complaint))
        .add("/pengaduan/foto/{id}", get(complaint_photo))
        .add("/cek-status", get(status_form))
        .add("/cek-status", post(check_status))
        .add("/login", get(login_form))
        .add("/login", post(login))
        .add("/logout", post(logout))
        .add("/dashboard", get(dashboard_redirect))
        .add("/admin/dashboard", get(admin_dashboard))
        .add("/admin/pengaduan", get(admin_complaints))
        .add("/admin/pengaduan/{id}", get(admin_show))
        .add("/admin/pengaduan/{id}/verify", post(verify_complaint))
        .add("/admin/pengaduan/{id}/reject", post(reject_complaint))
        .add("/admin/laporan", get(report_index))
        .add("/admin/laporan/pdf", get(report_print))
        .add("/bidang/dashboard", get(bidang_dashboard))
        .add("/bidang/pengaduan", get(bidang_complaints))
        .add("/bidang/pengaduan/{id}", get(bidang_show))
        .add("/bidang/pengaduan/{id}/tindak-lanjut", post(add_follow_up))
        .add("/ketua/dashboard", get(ketua_dashboard))
        .add("/ketua/pengaduan", get(ketua_complaints))
        .add("/ketua/pengaduan/{id}", get(ketua_show))
        .add("/ketua/laporan", get(report_index))
        .add("/ketua/laporan/pdf", get(report_print))
}

#[cfg(test)]
mod tests {
    use super::photo_extension;

    #[test]
    fn accepts_jpeg_and_png_with_matching_signatures() {
        assert_eq!(
            photo_extension("image/jpeg", &[0xff, 0xd8, 0xff, 0x00]),
            Some("jpg")
        );
        assert_eq!(
            photo_extension("image/png", b"\x89PNG\r\n\x1a\nrest"),
            Some("png")
        );
    }

    #[test]
    fn rejects_mismatched_mime_types_and_signatures() {
        assert_eq!(photo_extension("image/jpeg", b"\x89PNG\r\n\x1a\n"), None);
        assert_eq!(photo_extension("image/png", &[0xff, 0xd8, 0xff]), None);
        assert_eq!(photo_extension("text/plain", b"not an image"), None);
    }
}
