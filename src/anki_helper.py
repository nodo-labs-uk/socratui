"""Adds Socratui's flashcards to an Anki collection and syncs it with AnkiWeb.

Socratui runs this with a Python that has Anki's library (`pip install anki`):

    python anki_helper.py DIR login   asks for the AnkiWeb login, downloads the collection
    python anki_helper.py DIR decks   prints the deck names as JSON
    python anki_helper.py DIR add     reads cards as JSON on stdin, adds them, syncs

DIR holds the collection and the login key. Errors go to stderr, with exit code 1.
"""

import getpass
import json
import os
import sys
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
        raise Failure("not logged in to AnkiWeb; run socratui anki-login") from None
    return SyncAuth(hkey=saved["hkey"], endpoint=saved.get("endpoint") or None)


def save_auth(folder: Path, auth: SyncAuth) -> None:
    path = folder / "auth.json"
    path.write_text(json.dumps({"hkey": auth.hkey, "endpoint": auth.endpoint}))
    os.chmod(path, 0o600)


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
    folder.mkdir(parents=True, exist_ok=True)
    col = Collection(str(folder / "collection.anki2"))
    try:
        username = input("AnkiWeb email: ").strip()
        password = getpass.getpass("AnkiWeb password: ")
        auth = col.sync_login(username, password, endpoint=None)
        out = col.sync_collection(auth, sync_media=False)
        if out.new_endpoint:
            auth.endpoint = out.new_endpoint
        if out.required in (out.FULL_SYNC, out.FULL_DOWNLOAD):
            # Socratui's copy is new and empty, so AnkiWeb's copy wins.
            col.close_for_full_sync()
            col.full_upload_or_download(auth=auth, server_usn=None, upload=False)
            col.reopen(after_full_sync=True)
        save_auth(folder, auth)
        print(f"Logged in. The collection has {col.note_count()} notes.")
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
