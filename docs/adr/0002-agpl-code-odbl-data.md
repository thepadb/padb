# Code is AGPL-3.0, data is ODbL 1.0

Code is AGPL-3.0 so anyone running a modified copy as a service must publish their changes; plain GPL would not cover a hosted site, and MIT would allow a closed fork. The database content is a separate work under ODbL 1.0, so anyone building on the data must credit it and share improvements alike. Once outside contributions land, relicensing the code needs every contributor's agreement, so treat it as permanent. The data may move to another free and open data licence under the contributor terms (ADR 0011), never to a closed one.

Import data from licence-compatible sources (e.g. CC0) where they exist. Where a source has no licence, read its website terms, and any other policy that covers use of its content, to decide whether its facts can be used:

* **Terms clearly prohibit reusing its facts or data:** don't import it without permission.
* **Terms are silent, unclear or only restrict copying the site itself:** bare facts (e.g. names, heights) may be imported, but never its text, images or other creative content.

Record the terms page and the date it was read beside the data's sources. A licence that is incompatible with ODbL still rules a source out.
