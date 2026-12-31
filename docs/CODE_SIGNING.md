# Code signing

ZledgerCraft uses the free code signing plan from SignPath Foundation for the
Windows installer. Signing is free for open-source projects. SignPath approves
each request and checks that the file was built by this repository on GitHub.

Current status: **not signed yet**. Wait for SignPath Foundation approval.

## What is ready in the repository

- `LICENSE`: MIT license (OSI approved).
- `README.md`: "Code signing policy" section with roles, privacy statement
  and the SignPath Foundation wording.
- GitHub releases built on GitHub-hosted runners (`v2.14.0`).
- `.github/workflows/build-windows.yml`: uploads the unsigned installer, asks
  SignPath to sign it, then uploads the signed installer as
  `ZledgerCraft-windows-installer`.
- The Linux AppImage is not affected. Linux has no code signing.

## Steps only the owner can do

1. Turn on two-factor authentication for the GitHub account
   (`minatolun-dotcom`). SignPath requires it.
2. Create a SignPath.io account and apply for the free
   **SignPath Foundation** open-source plan for
   `https://github.com/minatolun-dotcom/ZledgerCraft`. Wait for approval.
3. Install the SignPath GitHub App (`https://github.com/apps/signpath`) on the
   `ZledgerCraft` repository.
4. In SignPath.io:
   - Add the predefined trusted build system **GitHub.com** to the
     organization and link it to the project.
   - Create an artifact configuration with slug `nsis-installer` (sample
     below) and set the product name and version.
   - Create a signing policy with slug `release-signing` and manual approval
     for each request.
   - Create an API token for a user with submitter permission.
5. In GitHub: **Settings → Secrets and variables → Actions**.
   - New repository secret: `SIGNPATH_API_TOKEN` (the token from SignPath).
   - New repository variables:
     - `SIGNPATH_ORGANIZATION_ID`
     - `SIGNPATH_PROJECT_SLUG`
     - `SIGNPATH_SIGNING_POLICY_SLUG`
     - `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG`
6. Run **Build releases** again.

Without these values the workflow still works and uploads the unsigned
installer, as before. With them, the workflow pauses while a SignPath
approver approves the request, then uploads the signed installer.

## Sample artifact configuration

The workflow uploads a zip (from `actions/upload-artifact`) that contains the
NSIS installer `ZledgerCraft_<version>_x64-setup.exe`. The workflow sends the
app version as the parameter `version`.

```xml
<artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
  <parameters>
    <parameter name="version" required="true" />
  </parameters>
  <zip-file>
    <pe-file path="ZledgerCraft_*_x64-setup.exe"
             product-name="ZledgerCraft"
             product-version="${version}">
      <authenticode-sign />
    </pe-file>
  </zip-file>
</artifact-configuration>
```

Check the exact product name and product version that the installer file
shows, and adjust the values if SignPath reports a mismatch. SignPath can
also generate a starting configuration from an uploaded sample file.

## After a signed build

1. Download the signed `ZledgerCraft-windows-installer` artifact.
2. On a Windows PC, open the file properties and check the **Digital
   Signatures** tab: signer is `SignPath Foundation`.
3. Replace the release asset `ZledgerCraft_2.14.0_x64-setup.exe` with the
   signed file and update the SHA-256 in the release notes.
4. New certificates still build SmartScreen reputation over time. A new
   installer can show a SmartScreen prompt at first.

## Cost and limits

- Cost: free for approved open-source projects.
- Publisher shown by Windows: `SignPath Foundation`.
- Every signing request needs manual approval.
- The project must stay open source (MIT license) with public source.
- SignPath may reject projects without known reputation or with commercial
  restrictions. In that case the next cheapest options are Certum Open Source
  in the cloud (about EUR 49 per year) or an OV certificate (about USD 129 per
  year and up).
