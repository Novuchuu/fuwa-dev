# Changelog

## 0.1.0 (26 November 2026)

The first Fuwa Dev.

- A card per Fuwa app (any folder with a fuwa-app.json): version, whether it matches GitHub, Build / Update PC / Publish.
- An app's page: Build release, Update this PC, Build APK, Publish; Version, Changelog, Release folder, Last log.
- Runs show their steps, how long is left (from earlier runs), the output as it comes, and Stop.
- Publish shows the files and notes first, then makes the GitHub release with the GitHub CLI.
- Add an app: pick its folder; one in the usual Fuwa shape gets a fuwa-app.json made for it.
