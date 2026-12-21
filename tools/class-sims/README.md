# Class sims for the four simple classes

Work in progress: the scripts and parameter files that tune Warrior, Paladin, Druid and Mage, and build their records in `stock/stock-system/records/classes/`. They were run from a scratch folder, so paths in them may still point there.

- `gen*.py` turn a parameter file into a sim record. `*_final*.json` are the parameter sets, the newest the latest.
- `war_build.py`, `pal_build.py`, `dru_pkg.py` and `mag_record.py` build each class's package record from its newest parameters.
- `healmodel.py` and `bloodmodel.py` are the healers' fast models. `dru_break.py` and `mag_break.py` find healers' breaking points.
- The `*probe*` folders are small Rust programs that run fights in the engine.

Not here: the patched engine copies some sims built against, such as the group sim's tank-targeting fix, and the run output.
