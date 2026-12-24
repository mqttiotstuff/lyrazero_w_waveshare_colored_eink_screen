#!/usr/bin/env python3
"""Print the links that open eink_frame.scad in the OpenSCAD Playground, one per view.

The playground downloads the file from GitHub, so the links show what is on `main`.
Run this again only if the repository, the branch or the names of the views change.
"""
import base64
import gzip
import json

VIEWER = "https://ochafik.com/openscad2/#"
MODEL = ("https://raw.githubusercontent.com/mqttiotstuff/"
         "lyrazero_w_waveshare_colored_eink_screen/main/physical_support/cad/eink_frame.scad")
VIEWS = {
    "simple_exploded": "Original back, exploded",
    "simple": "Original back, assembled",
    "exploded": "Printed back, exploded",
    "open": "Printed back, open",
    "wood": "Wooden back, exploded",
    "desk": "Desk cradle",
    "carrier": "Carrier plate",
    "cover": "Cover",
}


def link(view, model=MODEL, **source):
    path = "/" + model.rsplit("/", 1)[1]
    state = {
        "params": {
            "activePath": path,
            "sources": [{"path": path, **(source or {"url": model})}],
            "vars": {"view": view},
            "features": [],
            "exportFormat2D": "svg",
            "exportFormat3D": "stl",
        },
        "view": {
            "layout": {"mode": "multi", "editor": False, "viewer": True, "customizer": True},
            "color": "#f9d72c",
        },
    }
    data = json.dumps(state, separators=(",", ":")).encode()
    return VIEWER + base64.b64encode(gzip.compress(data, mtime=0)).decode()


if __name__ == "__main__":
    for view, label in VIEWS.items():
        print(f"- [{label}]({link(view)})")
