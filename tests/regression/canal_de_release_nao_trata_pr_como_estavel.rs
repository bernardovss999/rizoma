// Build de pull request entra no canal preview; o checksum em modo binário também conta.
use crate::contratos::canal_release::{
    cli_archive_tar_command, newest_cli_release_version, parse_checksums, release_channel_of, release_resource_attributes, CliChannel,
    ReleaseChannel,
};

#[test]
fn canal_checksum_e_tar_do_windows() {
    assert_eq!(release_channel_of("0.1.2"), ReleaseChannel::Stable);
    assert_eq!(release_channel_of("0.1.2-nightly.20261025.1"), ReleaseChannel::Nightly);
    assert_eq!(release_channel_of("0.1.2-preview.20261025.1"), ReleaseChannel::Preview);
    assert_eq!(release_channel_of("0.1.2-pr.24340.123"), ReleaseChannel::Preview);
    let attributes = release_resource_attributes(ReleaseChannel::Stable, &[("deployment.environment.name", "staging"), ("t3code.release.channel", "")]);
    assert_eq!(attributes[0], ("t3code.release.channel", "stable".to_owned()));
    assert_eq!(attributes[1].1, "staging");
    assert_eq!(release_resource_attributes(ReleaseChannel::Dev, &[])[1].1, "development");

    let text = format!("{}\n{}\nnot a checksum line\n", format!("{}  t3-1.2.3-linux-x64.tar.gz", "a".repeat(64)), format!("{} *t3-1.2.3-win32-x64.zip", "B".repeat(64)));
    let checksums = parse_checksums(&text);
    assert_eq!(checksums.len(), 2);
    assert_eq!(checksums[0].1, "a".repeat(64));
    assert_eq!(checksums[1].0, "t3-1.2.3-win32-x64.zip");
    assert_eq!(checksums[1].1, "b".repeat(64));
    assert_eq!(cli_archive_tar_command("linux", None, None), "tar");
    assert_eq!(cli_archive_tar_command("win32", Some(r"D:\Win"), None), r"D:\Win\System32\tar.exe");
    assert_eq!(cli_archive_tar_command("win32", None, None), r"C:\Windows\System32\tar.exe");

    let releases = [
        ("v1.2.4-preview.20260912.9", true),
        ("v1.2.4-preview.20260912.8", false),
        ("v1.2.4-nightly.20260912.7", false),
        ("desktop-preview", false),
        ("v1.2.3", false),
        ("v1.2.3-nightly.20260911.2", false),
    ];
    assert_eq!(newest_cli_release_version(&releases, CliChannel::Preview), Some("1.2.4-preview.20260912.8"));
    assert_eq!(newest_cli_release_version(&releases, CliChannel::Nightly), Some("1.2.4-nightly.20260912.7"));
    assert_eq!(newest_cli_release_version(&releases, CliChannel::Stable), Some("1.2.3"));
    assert_eq!(newest_cli_release_version(&[("v1.2.3", false)], CliChannel::Preview), None);
}
