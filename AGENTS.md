# Repository workflow

- GitHub remote: https://github.com/koreforger/your-brain.
- Use `develop` for ongoing work; `main` is the stable branch.
- After completing and validating requested changes, commit and push the relevant work to GitHub in the same task. The user has requested that GitHub stay updated. Do not leave completed changes only on this PC.
- Fetch before pushing; never force-push or discard unrelated changes. Report a push failure explicitly.
- Run `npm test` and `npm run build` for application changes. Check the GitHub Actions result after pushing workflow changes.
- Release only when requested: keep package.json, package-lock.json, both Cargo package versions and tauri.conf.json aligned; add Release-VERSION.md; push a `vVERSION` tag at the intended commit. The release workflow builds and publishes Windows binaries.
- Keep credentials, local databases, generated binaries and build output out of Git.
