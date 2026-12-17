//! The Creditcoin client accepts answers above jsonrpsee's 10 MiB default.

use cc_client::ws_fixture::WsFixture;

#[tokio::test]
async fn client_reads_a_storage_value_larger_than_ten_mib() {
    let fixture = WsFixture::start().await;
    let client = cc_client::Client::new_read_only(&fixture.url)
        .await
        .unwrap();

    // 12 MiB of value is a ~24 MiB hex answer: over the old limit, under the new one.
    let bytes = 12 * 1024 * 1024;
    fixture.chain.set_storage_value_bytes(bytes);
    let value = client
        .api()
        .storage()
        .at_latest()
        .await
        .unwrap()
        .fetch_raw(vec![0u8; 32])
        .await
        .expect("a large answer is accepted")
        .expect("value present");
    assert_eq!(value.len(), bytes);
}
