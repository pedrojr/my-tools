# Security policy

## Supported versions

Only the latest release receives security fixes.

## Reporting a vulnerability

Do not open a public issue for a security problem. Use GitHub's [private vulnerability reporting](https://github.com/pedrojr/gmeet/security/advisories/new) instead.

Include the gmeet version, your operating system and the steps to reproduce. You should get a reply within a week.

## What gmeet handles

- An OAuth token with read-only access to your calendar events and your email address. It is stored in the system keyring, or in a file readable only by your user when no keyring exists.
- The list of Chrome profiles, read from Chrome's `Local State` file. gmeet does not read cookies or saved passwords.

Reports about either of these are especially useful.
