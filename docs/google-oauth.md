# Google OAuth client for gmeet

Release builds of gmeet carry the project's own OAuth client, so users only click "Sign in with Google" and approve access in the browser. CI reads the client from the `GMEET_OAUTH_CLIENT_ID` and `GMEET_OAUTH_CLIENT_SECRET` secrets at build time. Google treats the secret of a "Desktop app" client as public, because it ships inside the program; the sign-in uses PKCE, which protects it.

Builds without these secrets still work: gmeet then asks for a `credentials.json` (see the gmeet README).

## One-time setup

1. Open the [Google Cloud console](https://console.cloud.google.com/) and create a project, for example `my-tools-gmeet`.
2. Enable the **Google Calendar API** for the project.
3. In **Google Auth Platform**:
   1. **Branding**: app name `gmeet`, a support email, and optionally the repository as the home page and [`PRIVACY.md`](../PRIVACY.md) as the privacy policy.
   2. **Audience**: user type **External**. Click **Publish app** so the status is **In production**. In "Testing", Google expires the refresh token after 7 days and users would have to sign in again every week.
   3. **Data access**: add the scopes `https://www.googleapis.com/auth/calendar.events.readonly` and `https://www.googleapis.com/auth/userinfo.email`.
   4. **Clients**: create a client of type **Desktop app** and copy its client ID and client secret.
4. Save them as repository secrets:

```powershell
gh secret set GMEET_OAUTH_CLIENT_ID
gh secret set GMEET_OAUTH_CLIENT_SECRET
```

The next build on CI embeds the client.

## Unverified app

`calendar.events.readonly` is a sensitive scope. Until Google verifies the app, the consent page warns that "Google hasn't verified this app", users continue through **Advanced** > **Go to gmeet (unsafe)**, and the client accepts at most 100 users. Verification removes both limits; it asks for a public home page and privacy policy, a short video of the sign-in, and an explanation of why the scopes are needed.
