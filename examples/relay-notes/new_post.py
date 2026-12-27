from datetime import datetime, timezone
from pathlib import Path
from secrets import token_hex

post = "p_" + token_hex(8)
path = Path("posts", post + ".md")
now = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
with path.open("x") as f:
    f.write(f'''+++
id = "{post}"
title = ""
published = "{now}"
summary = ""
draft = true
+++

''')
print(f"Edit {path} and set draft = false when ready.")
