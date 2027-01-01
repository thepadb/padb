# The UK is recorded as its four countries

A record in the UK is in England, Northern Ireland, Scotland or Wales, recorded by its ISO 3166-2 code: `GB-ENG`, `GB-NIR`, `GB-SCT` or `GB-WLS`. Every other country keeps its ISO 3166-1 alpha-2 code. `GB` itself is refused, in saves and in the public API's `country` filter, so a record never says only "United Kingdom" and each place has one code.

People look for Parks in Scotland or Wales, not only in the UK, and both are countries in their own right. Consumers who want the whole UK take every code starting `GB-`. Pickers list the four under "United Kingdom"; everywhere else each shows by its own name.

We chose this over `GB` with an optional second field, which needs a rule for when it's blank and a second filter, and over invented codes such as `EN`, which consumers can't look up. Other countries' states and provinces aren't countries, so they stay out.
