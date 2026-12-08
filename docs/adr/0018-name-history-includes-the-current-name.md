# Name History includes the current name

Name History holds every name a record has had, oldest first, and its last entry is the current name, the same way Status History ends with the current Status. Before this it held only former names, so the date the current name was first used was never recorded, and a rename lost it. Editing in place (#41) also needs it: a name's pencil offers "It was renamed", which adds an entry, or "Fix a mistake", which corrects the last one, and both are only changes to Name History.

* Every Park has at least one Name History entry; a save with an empty Name History is refused.
* `parks.name` stays as a copy of the last entry, for lists, search and sorting. The Park's save function sets it from Name History in the same transaction that saves it (saved whole, ADR 0012). Clients never send a name on its own: a write's only name is its Name History.
* Existing Parks were migrated by appending their name, with an unknown first-used date, wherever their last entry was not already it, each as a system Revision with a Change Feed entry.
* Rides and Resorts follow the same rule when they get Name History.
* The rule is held by the app, not the database. While a deploy rolls over, or after an image is rolled back (ADR 0017), the previous app still accepts a name apart from Name History and a Park with none. When this shipped only the system Contributor wrote, so no such save was made; a later deploy that could meet one should repair it the way the migration does.

We rejected keeping the name apart and listing only former names, because a rename would then have to move the old name into the history and date the new one in two places, and a correction and a rename could not be told apart.
