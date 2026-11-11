"""Streaming first-model mmCIF topology reader, without optional parser packages.

Two passes keep only one atom row of text alive, then fill compact arrays. Atom
and author chain/residue identities remain in input order, including alternate
locations and insertion codes. No connectivity, masses or charges are guessed.
"""
import re
from pathlib import Path


def tokens(path):
    """CIF 1.1 whitespace, comments, quoted values and semicolon text fields."""
    with Path(path).open(encoding="utf-8-sig") as stream:
        for line in stream:
            if line.startswith(";"):
                parts = [line[1:]]
                for continuation in stream:
                    if continuation.startswith(";"):
                        break
                    parts.append(continuation)
                else:
                    raise ValueError("Unterminated mmCIF text field")
                yield "".join(parts).rstrip("\r\n"), True
                continue
            i = 0
            while i < len(line):
                if line[i].isspace():
                    i += 1
                elif line[i] == "#":
                    break
                elif line[i] in "\"'":
                    quote = line[i]
                    start = i = i + 1
                    while i < len(line) and not (line[i] == quote and
                            (i + 1 == len(line) or line[i + 1].isspace())):
                        i += 1
                    if i == len(line):
                        raise ValueError("Unterminated mmCIF quoted value")
                    yield line[start:i], True
                    i += 1
                else:
                    end = i + 1
                    while end < len(line) and not line[end].isspace():
                        end += 1
                    yield line[i:end], False
                    i = end


def atom_rows(path, cells):
    """Visit every loop, retaining only atom_site rows from the first model."""
    source = iter(tokens(path))
    pending = None
    model = None
    atom_loop = False
    while True:
        item = pending if pending is not None else next(source, None)
        pending = None
        if item is None:
            return
        value, quoted = item
        if not quoted and value.lower() == "loop_":
            columns = []
            item = next(source, None)
            while item is not None and not item[1] and item[0].startswith("_"):
                columns.append(item[0].lower())
                item = next(source, None)
            if not columns:
                raise ValueError("mmCIF loop has no columns")
            is_atoms = columns[0].startswith("_atom_site.")
            if is_atoms and atom_loop:
                raise ValueError("Multiple mmCIF atom_site loops are ambiguous")
            atom_loop |= is_atoms
            names = {name.split(".", 1)[-1]: i for i, name in enumerate(columns)}
            while item is not None:
                if not item[1] and (item[0].startswith("_") or item[0].lower() in
                        ("loop_", "stop_", "global_") or item[0].lower().startswith(("data_", "save_"))):
                    pending = item
                    break
                row = [item[0]]
                for _ in range(len(columns) - 1):
                    item = next(source, None)
                    if item is None:
                        raise ValueError("Incomplete mmCIF loop row")
                    row.append(item[0])
                if is_atoms:
                    current = row[names["pdbx_pdb_model_num"]] if "pdbx_pdb_model_num" in names else "1"
                    if model is None:
                        model = current
                    if current == model:
                        yield names, row
                item = next(source, None)
        elif not quoted and value.startswith("_"):
            item = next(source, None)
            if item is None:
                raise ValueError("Missing mmCIF item value")
            if value.lower().startswith("_cell."):
                cells[value.lower()[6:]] = item[0]


def read_universe(path, cancel=lambda: None):
    import MDAnalysis as mda
    import numpy as np

    cells = {}
    count = 0
    for _, _row in atom_rows(path, cells):
        count += 1
        if count % 8192 == 0:
            cancel()
    if count == 0:
        raise ValueError("mmCIF contains no atom coordinates")
    positions = np.empty((count, 3), dtype=np.float32)
    atom_resindex = np.empty(count, dtype=np.intp)
    attributes = {key: np.empty(count, dtype=object) for key in
                  ("names", "elements", "chainIDs", "altLocs", "record_types")}
    ids = np.empty(count, dtype=np.intp)
    factors = np.empty(count, dtype=np.float32)
    occupancy = np.empty(count, dtype=np.float32)
    residues, segments, strings = {}, {}, {}
    resids, resnames, icodes, residue_segindex = [], [], [], []

    def intern(value):
        return strings.setdefault(value, value)

    for i, (columns, row) in enumerate(atom_rows(path, {})):
        if i >= count:
            raise ValueError("mmCIF changed while loading")
        def get(*keys, default=""):
            for key in keys:
                if key in columns and row[columns[key]] not in (".", "?"):
                    return row[columns[key]]
            return default
        chain = get("auth_asym_id", "label_asym_id", default="system")
        resid = int(get("auth_seq_id", "label_seq_id", default="0"))
        resname = get("auth_comp_id", "label_comp_id", default="UNK")
        icode = get("pdbx_pdb_ins_code")
        key = (chain, resid, icode, resname)
        if key not in residues:
            residues[key] = len(residues)
            resids.append(resid)
            resnames.append(intern(resname))
            icodes.append(intern(icode))
            residue_segindex.append(segments.setdefault(chain, len(segments)))
        atom_resindex[i] = residues[key]
        attributes["names"][i] = intern(get("auth_atom_id", "label_atom_id", default="X"))
        attributes["elements"][i] = intern(get("type_symbol").capitalize())
        attributes["chainIDs"][i] = intern(chain)
        attributes["altLocs"][i] = intern(get("label_alt_id"))
        record = get("group_pdb", default="ATOM")
        if record not in ("ATOM", "HETATM"):
            raise ValueError("Invalid mmCIF atom record type")
        attributes["record_types"][i] = intern(record)
        ids[i] = int(get("id", default=str(i + 1)))
        factors[i] = float(get("b_iso_or_equiv", default="0"))
        occupancy[i] = float(get("occupancy", default="1"))
        positions[i] = [float(get("cartn_" + axis)) for axis in "xyz"]
        if i % 8192 == 0:
            cancel()
    if i + 1 != count or not np.isfinite(positions).all():
        raise ValueError("Invalid or changed mmCIF coordinates")
    universe = mda.Universe.empty(count, n_residues=len(residues), n_segments=len(segments),
        atom_resindex=atom_resindex, residue_segindex=residue_segindex, trajectory=True)
    for name, values in attributes.items():
        universe.add_TopologyAttr(name, values)
    for name, values in (("ids", ids), ("tempfactors", factors), ("occupancies", occupancy),
            ("resids", resids), ("resnums", resids), ("resnames", resnames),
            ("icodes", icodes), ("segids", list(segments))):
        universe.add_TopologyAttr(name, values)
    universe.atoms.positions = positions
    keys = ("length_a", "length_b", "length_c", "angle_alpha", "angle_beta", "angle_gamma")
    if all(key in cells and cells[key] not in (".", "?") for key in keys):
        dimensions = np.array([float(re.sub(r"\([0-9]+\)$", "", cells[key])) for key in keys])
        if not np.array_equal(dimensions, [1, 1, 1, 90, 90, 90]):
            if not np.isfinite(dimensions).all() or np.any(dimensions[:3] <= 0) or np.any(dimensions[3:] <= 0) or np.any(dimensions[3:] >= 180):
                raise ValueError("Invalid mmCIF cell")
            universe.dimensions = dimensions
    return universe
