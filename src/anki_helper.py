"""Adds Socratui's flashcards to an Anki collection and syncs it with AnkiWeb.

Socratui runs this with a Python that has Anki's library (`pip install anki`):

    python anki_helper.py DIR login   reads {"email", "password"} on stdin, logs in to
                                      AnkiWeb and downloads the collection
    python anki_helper.py DIR decks   prints the deck names as JSON
    python anki_helper.py DIR add     reads cards as JSON on stdin, adds them, syncs

DIR holds the collection and the login key. Errors go to stderr, with exit code 1.
"""

import json
import os
import sys
import tempfile
from pathlib import Path

from anki.collection import Collection
from anki.notes import NoteFieldsCheckResult
from anki.sync_pb2 import SyncAuth


class Failure(Exception):
    pass


def load_auth(folder: Path) -> SyncAuth:
    try:
        saved = json.loads((folder / "auth.json").read_text())
    except FileNotFoundError:
        raise Failure("not connected to AnkiWeb; connect it in Socratui's settings (s)") from None
    return SyncAuth(hkey=saved["hkey"], endpoint=saved.get("endpoint") or None)


def save_auth(folder: Path, auth: SyncAuth, email: str | None = None) -> None:
    path = folder / "auth.json"
    if email is None:
        email = json.loads(path.read_text()).get("email")
    # Created readable by the owner only, before the key is written.
    path.touch(mode=0o600)
    os.chmod(path, 0o600)
    path.write_text(json.dumps({"hkey": auth.hkey, "endpoint": auth.endpoint, "email": email}))


def sync(col: Collection, folder: Path, auth: SyncAuth) -> None:
    out = col.sync_collection(auth, sync_media=False)
    if out.new_endpoint:
        auth.endpoint = out.new_endpoint
        save_auth(folder, auth)
    if out.required not in (out.NO_CHANGES, out.NORMAL_SYNC):
        raise Failure(
            "AnkiWeb wants a full sync, which would replace one side; "
            "sync once in the Anki app to choose which side to keep"
        )


def login(folder: Path) -> None:
    """Logs in, then replaces Socratui's copy of the collection with AnkiWeb's.
    A failed login leaves the old copy and key as they were."""
    given = json.load(sys.stdin)
    email = given["email"].strip()
    folder.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as scratch:
        probe = Collection(str(Path(scratch) / "login.anki2"))
        try:
            auth = probe.sync_login(email, given["password"], endpoint=None)
        except Exception as error:
            raise Failure(f"AnkiWeb did not accept the login: {error}") from None
        finally:
            probe.close()
    for old in folder.glob("collection.anki2*"):
        old.unlink()
    col = Collection(str(folder / "collection.anki2"))
    try:
        out = col.sync_collection(auth, sync_media=False)
        if out.new_endpoint:
            auth.endpoint = out.new_endpoint
        if out.required in (out.FULL_SYNC, out.FULL_DOWNLOAD):
            # Socratui's copy is new and empty, so AnkiWeb's copy wins.
            col.close_for_full_sync()
            col.full_upload_or_download(auth=auth, server_usn=None, upload=False)
            col.reopen(after_full_sync=True)
        save_auth(folder, auth, email)
        print(json.dumps({"notes": col.note_count()}))
    finally:
        col.close()


def decks(folder: Path) -> None:
    load_auth(folder)
    col = Collection(str(folder / "collection.anki2"))
    try:
        print(json.dumps(sorted(d.name for d in col.decks.all_names_and_ids())))
    finally:
        col.close()


def add(folder: Path) -> None:
    """Each card is {"deck", "front", "back", "tags"}, with HTML fields. Prints
    "added" or "present" per card: present means the collection had its front."""
    cards = json.load(sys.stdin)
    auth = load_auth(folder)
    col = Collection(str(folder / "collection.anki2"))
    try:
        # Sync first, so a full sync stops the run before anything changes.
        sync(col, folder, auth)
        basic = col.models.by_name("Basic")
        if basic is None:
            raise Failure('the collection has no "Basic" note type')
        results = []
        for card in cards:
            note = col.new_note(basic)
            note.fields[0] = card["front"]
            note.fields[1] = card["back"]
            note.tags = card["tags"]
            if note.fields_check() == NoteFieldsCheckResult.DUPLICATE:
                results.append("present")
                continue
            col.add_note(note, col.decks.id(card["deck"], create=True))
            results.append("added")
        if "added" in results:
            sync(col, folder, auth)
        print(json.dumps(results))
    finally:
        col.close()


def main() -> None:
    folder, command = Path(sys.argv[1]), sys.argv[2]
    try:
        {"login": login, "decks": decks, "add": add}[command](folder)
    except Failure as error:
        sys.exit(str(error))
    except Exception as error:
        sys.exit(f"{type(error).__name__}: {error}")


if __name__ == "__main__":
    main()
