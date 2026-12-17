# Desktop app now, with Discord access behind a seam

Delivery Staff already free up phone space by copying photos to a PC, so the app is a cross-platform desktop app whose interface is the Proof Folder structure (`<Customer>/<YYYY-MM-DD>/`), not a web app with browser uploads. It runs on one office computer and holds the bot token itself for now; all Discord access sits behind one seam so that, when uploading from staff's personal computers is needed, that part moves to a small central server (holding the token, with Google sign-in) without changing the folder workflow.

## Considered Options

- **Web app from day one**: easier path to "any computer", but a browser can't manage local folders, which would throw away the workflow staff already have.
- **Desktop app holding the bot token on every computer**: rejected for the future multi-computer setup, because the token can't live on personal machines.
