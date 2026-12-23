# Clean-room policy

Tax Return 4 All is an independent implementation. Its rules come from public primary sources (IRS,
California FTB, NYS-DTF, and state revenue agency forms, instructions, publications, statutes).
Commercial tax software is used only as a **black-box oracle**, the way an interoperability clean
room uses a reference device: we compare outputs and never study how it works inside.

## Commercial tax software

Owner decision, 2026-10-30: the oracle may be run by the owner or by an agent acting for the owner.
Who operates it makes no difference to what we learn from it, which is printed outputs for given
inputs. What stays forbidden is any attempt to learn how the software works internally.

Allowed, for the owner and for agents:
- running the owner's licensed copy **through its ordinary user interface** — the same clicks,
  keystrokes and on-screen text a person uses — including automation that drives that interface
  (Windows UI Automation, keyboard input, screenshots);
- entering a **synthetic** scenario from `fixtures/parity/`, with a fictitious identity;
- saving or printing the resulting return as a PDF outside the repository. Our harness reads values
  from official form lines in that PDF and diffs them against our output.

Forbidden, for everyone on this project, people and agents alike:
- **reverse engineering of any kind**: decompiling, disassembling, debugging, tracing, hooking or
  injecting into the process; inspecting program binaries, libraries, scripts, resources, data files
  (`.tax20xx`), databases, caches, logs or settings; capturing or inspecting network traffic;
  reading the process's memory;
- **copying its expression into the repository**: help text, interview wording, screen layouts or
  flows, worksheets, explanations or calculations. Automation may locate controls by their visible
  labels at run time, but driver scripts keep only the minimum labels needed to operate the screens,
  and never record its explanations or tax logic;
- copying any non-form content from its printouts (its own supporting worksheets and statements are
  its expression; only the values on official IRS/FTB form lines are used as facts);
- **filing or paying anything.** Never e-file, transmit, print for mailing, buy, upgrade, pay a fee
  or submit to any tax agency. Automation must refuse to activate such controls and stop instead;
- entering or opening **real taxpayer data** during an agent-operated session. The owner's real
  returns stay under the private-data rules in AGENTS.md and docs/CONVENTIONS.md.

When our result disagrees with the oracle, the question is resolved **from primary agency sources**,
not by matching the oracle. If the sources support the oracle, fix our rule and cite the source;
if they support us, record the discrepancy in the fixture with the citation.

Keep any comparison provenance in private storage, separate from source-derived answer keys.

## Other software

- Public-domain US-government material may be consulted and reused: IRS/FTB forms and instructions,
  and IRS Direct File's source code (published as a public-domain work).
- Open-source tax projects under licenses incompatible with `Apache-2.0` (GPL, AGPL, ...) may
  not be copied from — no code, no tables transcribed from their sources. Read the IRS source instead.
- Permissively licensed code may be used with attribution when its license allows it.
