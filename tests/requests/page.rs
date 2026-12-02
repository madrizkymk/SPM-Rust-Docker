use dash_rust::app::App;
use loco_rs::testing::prelude::*;
use serial_test::serial;

/// The public landing page for the complaint system.
#[tokio::test]
#[serial]
async fn can_get_home_page() {
    request::<App, _, _>(|request, _ctx| async move {
        let res = request.get("/").await;

        assert_eq!(res.status_code(), 200);
        assert!(
            res.text().contains("Sampaikan pengaduan"),
            "expected the complaint landing page, got: {}",
            res.text()
        );
    })
    .await;
}

#[tokio::test]
#[serial]
async fn public_forms_render_with_csrf_fields() {
    request::<App, _, _>(|request, _ctx| async move {
        let complaint = request.get("/pengaduan").await;
        assert_eq!(complaint.status_code(), 200);
        let complaint_html = complaint.text();
        assert!(complaint_html.contains("name=\"authenticity_token\""));
        assert!(complaint_html.contains("name=\"nama\""));
        assert!(complaint_html.contains("name=\"foto\""));

        let login = request.get("/login").await;
        assert_eq!(login.status_code(), 200);
        assert!(login.text().contains("Masuk ke sistem"));
    })
    .await;
}
