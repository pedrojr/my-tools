# Code signing setup

The release workflow signs the six apps and the installer with [SignPath](https://signpath.io), through the free [SignPath Foundation](https://signpath.org) program for open source projects. Signing only runs for `v*` tags and only when the `SIGNPATH_API_TOKEN` secret exists. Without it, CI builds and releases unsigned files as before.

The SignPath Foundation only accepts public repositories with an OSI license, so the repository must be public before you apply.

## One-time setup

1. Make the repository public.
2. Apply at <https://signpath.org/apply>. The project must meet the [conditions](https://signpath.org/terms), including the "Code signing policy" section in the README.
3. Once approved, in the SignPath web app:
   1. Link the project to the predefined trusted build system "GitHub.com" and install the SignPath GitHub app on this repository.
   2. Create the project with the slug `my-tools`.
   3. Create two artifact configurations with the slugs `apps` and `installer`, using the XML in [`.signpath/artifact-configurations`](../.signpath/artifact-configurations).
   4. Use the signing policy `release-signing` (created by the Foundation).
   5. Create an API token for a CI user that is a submitter on that policy.
4. In the GitHub repository settings:
   - secret `SIGNPATH_API_TOKEN`: the API token;
   - variable `SIGNPATH_ORGANIZATION_ID`: the SignPath organization ID;
   - optional variables `SIGNPATH_PROJECT_SLUG` and `SIGNPATH_POLICY_SLUG`, only if the slugs differ from `my-tools` and `release-signing`.

```powershell
gh secret set SIGNPATH_API_TOKEN
gh variable set SIGNPATH_ORGANIZATION_ID --body "<organization id>"
```

## What happens on a release tag

1. CI builds the apps and uploads them as the `unsigned-apps` artifact.
2. SignPath signs them (artifact configuration `apps`). Each request waits for manual approval by an approver of the project, then CI copies the signed files over the unsigned ones.
3. CI builds the installer from the signed apps and sends it to SignPath (configuration `installer`).
4. CI checks that every executable has a valid signature and the `release` job publishes the signed installer.

The uninstaller (`unins000.exe`) that Inno Setup writes during the installation is not signed, because Inno Setup can only sign it with a sign tool available while compiling.
