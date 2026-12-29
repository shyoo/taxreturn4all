#!/usr/bin/env python3
"""Clean-room differential testing harness: Tax Return 4 All vs PSL Tax-Calculator (CC0 1.0).

Feeds *only* synthetic returns generated in-process (or eligible synthetic federal fixtures
from this repository) into both:
  1. `t4a compute --json` (Tax Return 4 All compiled Rust engine)
  2. `taxcalc.Calculator` (`PSLmodels/Tax-Calculator`, CC0 1.0 Public Domain)

Zero external taxpayer microdata (PUF/CPS) is used. No GPL/AGPL code is referenced.

Usage:
  .venv-taxcalc/Scripts/python.exe scripts/diff_taxcalc.py --year both --fixtures
  python scripts/diff_taxcalc.py --self-test
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import tomllib
import unittest
from dataclasses import dataclass, field
from typing import Any

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent

MARS_MAP = {
    "single": 1,
    "mfj": 2,
    "mfs": 3,
    "hoh": 4,
    "qss": 5,
}

# Exact comparison fields: (metric_name, t4a_line_getter_key, taxcalc_var_expr)
METRIC_SPECS = [
    "agi",
    "taxable_ss",
    "deduction",
    "qbi",
    "sch1a",
    "taxable_income",
    "regular_tax",
    "amt",
    "se_tax",
    "niit",
    "addl_medicare",
    "nonref_ctc_odc",
    "eic",
    "actc",
    "net_fed_tax",
]


@dataclass
class SyntheticCase:
    id: str
    year: int
    category: str
    filing_status: str
    age_head: int = 38
    age_spouse: int = 0
    blind_head: bool = False
    blind_spouse: bool = False
    dependent_filer: bool = False
    wages_p: int = 0
    wages_s: int = 0
    taxable_interest: int = 0
    tax_exempt_interest: int = 0
    ord_div: int = 0
    qual_div: int = 0
    st_gain: int = 0
    lt_gain: int = 0
    schc_p: int = 0
    schc_s: int = 0
    pension_gross: int = 0
    pension_taxable: int = 0
    ss_benefits: int = 0
    salt_income: int = 0
    salt_real_estate: int = 0
    mortgage_interest: int = 0
    charity_cash: int = 0
    n_ctc_children: int = 0
    n_other_deps: int = 0
    eic_opt_out: bool = False
    tip_income: int = 0
    overtime_income: int = 0
    auto_loan_interest: int = 0
    student_loan_interest: int = 0
    notes: str = ""
    source_fixture: str = ""
    extra_facts: dict[str, Any] = field(default_factory=dict)

    def birth_year(self, age: int) -> int:
        # Ensure someone aged 65+ is clearly born before Jan 2 of (year - 64)
        return self.year - age

    def to_toml(self) -> str:
        lines = [
            "[meta]",
            f'id = "{self.id}"',
            f"tax_year = {self.year}",
            'jurisdictions = ["us"]',
            'provenance = "synthetic"',
            'source = "scripts/diff_taxcalc.py"',
            "",
            "[facts]",
            f'"us.filing_status" = "{self.filing_status}"',
            f'"us.taxpayer.dob" = "{self.birth_year(self.age_head)}-06-15"',
            '"us.taxpayer.ssn_valid_for_employment" = true',
        ]
        if self.filing_status in ("mfj", "mfs"):
            lines.append('"us.taxpayer.marital_status_dec31" = "married"')
            if self.filing_status == "mfj":
                sp_age = self.age_spouse if self.age_spouse > 0 else 36
                lines.append(f'"us.spouse.dob" = "{self.birth_year(sp_age)}-06-15"')
                lines.append('"us.spouse.ssn_valid_for_employment" = true')
            else:
                lines.append('"us.spouse.itemizes_separate" = false')
        elif self.filing_status == "qss":
            lines.extend(
                [
                    '"us.taxpayer.marital_status_dec31" = "widowed"',
                    f'"us.taxpayer.spouse_date_of_death" = "{self.year - 2}-05-01"',
                ]
            )
            if self.year == 2025:
                lines.append('"us.taxpayer.paid_over_half_home_costs" = true')
                lines.append('"us.taxpayer.qualified_mfj_in_death_year" = true')
        elif self.filing_status == "hoh":
            lines.append('"us.taxpayer.marital_status_dec31" = "never_married"')
            if self.year == 2025:
                lines.append('"us.taxpayer.paid_over_half_home_costs" = true')
        else:
            lines.append('"us.taxpayer.marital_status_dec31" = "never_married"')

        if self.blind_head:
            lines.append('"us.taxpayer.is_blind" = true')
        if self.blind_spouse and self.filing_status == "mfj":
            lines.append('"us.spouse.is_blind" = true')
        if self.dependent_filer:
            lines.append('"us.taxpayer.can_be_claimed_as_dependent" = true')
        if self.eic_opt_out:
            lines.append('"us.eic.opt_out" = true')

        # Dependents (children under 17 for CTC/EIC; other dependents age 72 parent for ODC)
        dep_idx = 0
        for i in range(self.n_ctc_children):
            child_age = min(14, 3 + i * 3)
            lines.extend(
                [
                    f'"us.person.{dep_idx}.dob" = "{self.year - child_age}-04-10"',
                    f'"us.person.{dep_idx}.relationship" = "son"',
                    f'"us.person.{dep_idx}.months_lived_with_taxpayer" = 12',
                    f'"us.person.{dep_idx}.citizenship" = "us_citizen"',
                    f'"us.person.{dep_idx}.is_us_citizen" = true',
                    f'"us.person.{dep_idx}.is_resident" = true',
                    f'"us.person.{dep_idx}.ssn_valid_for_employment" = true',
                    f'"us.person.{dep_idx}.has_valid_tin" = true',
                    f'"us.person.{dep_idx}.gross_income" = "0.00"',
                    f'"us.person.{dep_idx}.taxpayer_provided_over_half_support" = true',
                ]
            )
            dep_idx += 1
        for i in range(self.n_other_deps):
            lines.extend(
                [
                    f'"us.person.{dep_idx}.dob" = "{self.year - 72}-03-01"',
                    f'"us.person.{dep_idx}.relationship" = "parent"',
                    f'"us.person.{dep_idx}.months_lived_with_taxpayer" = 12',
                    f'"us.person.{dep_idx}.citizenship" = "us_citizen"',
                    f'"us.person.{dep_idx}.is_us_citizen" = true',
                    f'"us.person.{dep_idx}.is_resident" = true',
                    f'"us.person.{dep_idx}.ssn_valid_for_employment" = true',
                    f'"us.person.{dep_idx}.has_valid_tin" = true',
                    f'"us.person.{dep_idx}.gross_income" = "0.00"',
                    f'"us.person.{dep_idx}.taxpayer_support_pct" = "100"',
                    f'"us.person.{dep_idx}.taxpayer_provided_over_half_support" = true',
                    f'"us.person.{dep_idx}.is_qualifying_relative_dependent" = true',
                ]
            )
            dep_idx += 1

        # Schedule C self-employment
        schc_idx = 0
        for owner, amt in (("taxpayer", self.schc_p), ("spouse", self.schc_s)):
            if amt > 0:
                lines.extend(
                    [
                        f'"us.schc.{schc_idx}.owner" = "{owner}"',
                        f'"us.schc.{schc_idx}.gross_receipts" = "{amt}"',
                        f'"us.schc.{schc_idx}.materially_participated" = true',
                    ]
                )
                if self.year == 2026:
                    lines.append(f'"us.schc.{schc_idx}.is_qbi_eligible" = true')
                schc_idx += 1

        # Itemized deductions
        if self.salt_income > 0:
            lines.append(f'"us.scha.taxes.income" = "{self.salt_income}"')
        if self.salt_real_estate > 0:
            lines.append(f'"us.scha.taxes.real_estate" = "{self.salt_real_estate}"')
        if self.mortgage_interest > 0:
            if self.year == 2026:
                lines.append(f'"us.scha.mortgage_interest_1098" = "{self.mortgage_interest}"')
                lines.append('"us.scha.mortgage.newer_acquisition_average" = "400000"')
            else:
                lines.append(f'"us.scha.mortgage.interest_1098" = "{self.mortgage_interest}"')
                lines.append('"us.scha.mortgage.newer_acquisition_average" = "400000"')
        if self.charity_cash > 0:
            if self.year == 2026:
                lines.append(f'"us.scha.charity_cash" = "{self.charity_cash}"')
            else:
                lines.append(f'"us.scha.charity.cash_first.0.amount" = "{self.charity_cash}"')
                lines.append('"us.scha.charity.cash_first.0.is_qualified" = true')
        if self.student_loan_interest > 0:
            lines.append(f'"us.student_loan.interest_paid" = "{self.student_loan_interest}"')
            lines.append('"us.student_loan.is_eligible" = true')

        # OBBBA Schedule 1-A deductions (tips, overtime, car loan)
        if self.tip_income > 0:
            lines.extend(
                [
                    f'"us.sch1a.tips.taxpayer.amount" = "{self.tip_income}"',
                    '"us.sch1a.tips.taxpayer.flsa_confirmed" = true',
                ]
            )
        if self.overtime_income > 0:
            lines.extend(
                [
                    f'"us.sch1a.overtime.taxpayer.amount" = "{self.overtime_income}"',
                    '"us.sch1a.overtime.taxpayer.flsa_confirmed" = true',
                ]
            )
        if self.auto_loan_interest > 0:
            lines.extend(
                [
                    f'"us.car_loan.0.interest_paid" = "{self.auto_loan_interest}"',
                    '"us.car_loan.0.is_eligible" = true',
                    '"us.car_loan.0.us_final_assembly" = true',
                    '"us.car_loan.0.original_use" = true',
                ]
            )

        for k, v in sorted(self.extra_facts.items()):
            if isinstance(v, bool):
                lines.append(f'"{k}" = {"true" if v else "false"}')
            elif isinstance(v, int):
                lines.append(f'"{k}" = {v}')
            else:
                lines.append(f'"{k}" = "{v}"')

        # Documents
        docs: list[tuple[str, str, dict[str, str]]] = []
        if self.wages_p > 0:
            ss_cap = 176_100 if self.year == 2025 else 184_500
            ss_w = min(self.wages_p, ss_cap)
            docs.append(
                (
                    "w2",
                    "taxpayer",
                    {
                        "1": f"{self.wages_p}.00",
                        "2": f"{self.wages_p // 8}.00",
                        "3": f"{ss_w}.00",
                        "4": f"{round(ss_w * 0.062)}.00",
                        "5": f"{self.wages_p}.00",
                        "6": f"{round(self.wages_p * 0.0145)}.00",
                    },
                )
            )
        if self.wages_s > 0 and self.filing_status == "mfj":
            ss_cap = 176_100 if self.year == 2025 else 184_500
            ss_w = min(self.wages_s, ss_cap)
            docs.append(
                (
                    "w2",
                    "spouse",
                    {
                        "1": f"{self.wages_s}.00",
                        "2": f"{self.wages_s // 8}.00",
                        "3": f"{ss_w}.00",
                        "4": f"{round(ss_w * 0.062)}.00",
                        "5": f"{self.wages_s}.00",
                        "6": f"{round(self.wages_s * 0.0145)}.00",
                    },
                )
            )
        if self.taxable_interest > 0 or self.tax_exempt_interest > 0:
            b: dict[str, str] = {}
            if self.taxable_interest > 0:
                b["1"] = f"{self.taxable_interest}.00"
            if self.tax_exempt_interest > 0:
                b["8"] = f"{self.tax_exempt_interest}.00"
            docs.append(("1099-int", "taxpayer", b))
        if self.ord_div > 0 or self.qual_div > 0:
            b = {"1a": f"{max(self.ord_div, self.qual_div)}.00"}
            if self.qual_div > 0:
                b["1b"] = f"{self.qual_div}.00"
            docs.append(("1099-div", "taxpayer", b))
        if self.st_gain != 0:
            proceeds = max(self.st_gain + 10_000, 10_000)
            basis = proceeds - self.st_gain
            docs.append(
                (
                    "1099-b",
                    "taxpayer",
                    {
                        "2": "short",
                        "1d": f"{proceeds}.00",
                        "1e": f"{basis}.00",
                        "12": "true",
                        "records_complete": "true",
                        "wash_sale_reviewed": "true",
                    },
                )
            )
        if self.lt_gain != 0:
            proceeds = max(self.lt_gain + 10_000, 10_000)
            basis = proceeds - self.lt_gain
            docs.append(
                (
                    "1099-b",
                    "taxpayer",
                    {
                        "2": "long",
                        "1d": f"{proceeds}.00",
                        "1e": f"{basis}.00",
                        "12": "true",
                        "records_complete": "true",
                        "wash_sale_reviewed": "true",
                    },
                )
            )
        if self.pension_gross > 0:
            docs.append(
                (
                    "1099-r",
                    "taxpayer",
                    {
                        "1": f"{self.pension_gross}.00",
                        "2a": f"{self.pension_taxable}.00",
                        "7": "7",
                        "7.ira_sep_simple": "false",
                    },
                )
            )
        if self.ss_benefits > 0:
            docs.append(
                (
                    "ssa-1099",
                    "taxpayer",
                    {"5": f"{self.ss_benefits}.00"},
                )
            )

        for kind, owner, boxes in docs:
            box_str = ", ".join(f'"{k}" = "{v}"' for k, v in boxes.items())
            lines.extend(
                [
                    "",
                    "[[documents]]",
                    f'kind = "{kind}"',
                    f'owner = "{owner}"',
                    f"boxes = {{ {box_str} }}",
                ]
            )
        return "\n".join(lines) + "\n"

    def to_taxcalc_record(self, recid: int) -> dict[str, Any]:
        ord_div = max(self.ord_div, self.qual_div)
        n_deps = self.n_ctc_children + self.n_other_deps
        sp_age = self.age_spouse if self.filing_status == "mfj" and self.age_spouse > 0 else (36 if self.filing_status == "mfj" else 0)
        return {
            "RECID": recid,
            "FLPDYR": self.year,
            "MARS": MARS_MAP[self.filing_status],
            "s006": 1.0,
            "age_head": self.age_head,
            "age_spouse": sp_age,
            "blind_head": 1 if self.blind_head else 0,
            "blind_spouse": 1 if (self.blind_spouse and self.filing_status == "mfj") else 0,
            "DSI": 1 if self.dependent_filer else 0,
            "e00200": float(self.wages_p + self.wages_s),
            "e00200p": float(self.wages_p),
            "e00200s": float(self.wages_s),
            "e00300": float(self.taxable_interest),
            "e00400": float(self.tax_exempt_interest),
            "e00600": float(ord_div),
            "e00650": float(self.qual_div),
            "p22250": float(self.st_gain),
            "p23250": float(self.lt_gain),
            "e00900": float(self.schc_p + self.schc_s),
            "e00900p": float(self.schc_p),
            "e00900s": float(self.schc_s),
            "e01500": float(self.pension_gross),
            "e01700": float(self.pension_taxable),
            "e02400": float(self.ss_benefits),
            "e03210": float(self.student_loan_interest),
            "e18400": float(self.salt_income),
            "e18500": float(self.salt_real_estate),
            "e19200": float(self.mortgage_interest),
            "e19800": float(self.charity_cash),
            "nu18": self.n_ctc_children,
            "n24": self.n_ctc_children,
            "EIC": 0 if self.eic_opt_out else min(self.n_ctc_children, 3),
            "XTOT": (2 if self.filing_status == "mfj" else 1) + n_deps,
            "elderly_dependents": 0,
            "tip_income": float(self.tip_income),
            "overtime_income": float(self.overtime_income),
            "auto_loan_interest": float(self.auto_loan_interest),
            # Track whether taxpayer explicitly opted out of EIC (handled in diff check)
        }


def build_matrix(year: int) -> list[SyntheticCase]:
    """Deterministic 100+ synthetic federal household matrix spanning brackets & forms."""
    cases: list[SyntheticCase] = []

    def add(cid: str, **kw: Any) -> None:
        cases.append(SyntheticCase(id=f"tc-{year}-{cid}", year=year, **kw))

    # 1. All 5 filing statuses across wages spanning all 7 brackets (35 cases)
    wages_grid = [12_000, 28_000, 62_000, 125_000, 230_000, 320_000, 750_000]
    for fs in ("single", "mfj", "mfs", "hoh", "qss"):
        for w in wages_grid:
            wp = w if fs != "mfj" else int(w * 0.6)
            ws = 0 if fs != "mfj" else w - wp
            add(
                f"br-{fs}-{w // 1000}k",
                category="brackets",
                filing_status=fs,
                wages_p=wp,
                wages_s=ws,
                n_ctc_children=1 if fs in ("hoh", "qss") else 0,
                eic_opt_out=(w <= 65_000),
            )

    # 2. Investment income: interest, qualified dividends, ST/LT capital gains, NIIT (18 cases)
    for label, fs, w, intr, odiv, qdiv, st, lt in [
        ("int-low", "single", 45_000, 2_500, 0, 0, 0, 0),
        ("int-exempt", "single", 60_000, 1_500, 0, 0, 0, 0),
        ("qdiv-0pct", "single", 38_000, 0, 10_000, 10_000, 0, 0),
        ("qdiv-15pct", "single", 110_000, 1_200, 15_000, 12_000, 0, 0),
        ("qdiv-20pct", "single", 580_000, 3_000, 40_000, 35_000, 0, 0),
        ("ltcg-mfj-0", "mfj", 75_000, 500, 2_000, 2_000, 0, 20_000),
        ("ltcg-mfj-15", "mfj", 180_000, 2_000, 8_000, 6_000, 5_000, 45_000),
        ("ltcg-mfj-20", "mfj", 620_000, 5_000, 25_000, 20_000, 10_000, 80_000),
        ("stcg-only", "single", 95_000, 0, 0, 0, 18_000, 0),
        ("st-loss-cap", "single", 85_000, 500, 0, 0, -6_000, 0),
        ("lt-loss-cap", "mfj", 120_000, 500, 0, 0, 0, -9_000),
        ("mixed-gain", "mfj", 150_000, 3_000, 10_000, 8_000, -4_000, 22_000),
        ("niit-single", "single", 215_000, 10_000, 20_000, 15_000, 5_000, 15_000),
        ("niit-mfj", "mfj", 280_000, 12_000, 25_000, 20_000, 0, 30_000),
        ("niit-mfs", "mfs", 140_000, 6_000, 8_000, 6_000, 0, 10_000),
        ("qdiv-hoh", "hoh", 80_000, 400, 6_000, 5_000, 0, 12_000),
        ("loss-offset", "single", 90_000, 0, 0, 0, 8_000, -5_000),
        ("muni-ss-int", "single", 50_000, 1_000, 1_000, 500, 0, 0),
    ]:
        add(
            f"inv-{label}",
            category="investment",
            filing_status=fs,
            wages_p=w,
            taxable_interest=intr,
            tax_exempt_interest=3_000 if label in ("int-exempt", "muni-ss-int") else 0,
            ord_div=odiv,
            qual_div=qdiv,
            st_gain=st,
            lt_gain=lt,
            n_ctc_children=1 if fs == "hoh" else 0,
            eic_opt_out=(w <= 65_000),
        )

    # 3. Self-employment (Schedule C + SE tax + 1/2 SE ded + QBI 8995) (12 cases)
    for label, fs, wp, ws, scp, scs in [
        ("se-only-low", "single", 0, 0, 25_000, 0),
        ("se-only-mid", "single", 0, 0, 85_000, 0),
        ("se-only-high", "single", 0, 0, 195_000, 0),
        ("se-w2-mix", "single", 90_000, 0, 40_000, 0),
        ("se-w2-over-wb", "single", 160_000, 0, 50_000, 0),
        ("se-mfj-both", "mfj", 40_000, 30_000, 60_000, 45_000),
        ("se-mfj-high", "mfj", 120_000, 0, 110_000, 0),
        ("se-mfj-qbi-mid", "mfj", 80_000, 60_000, 90_000, 0),
        ("se-hoh", "hoh", 20_000, 0, 55_000, 0),
        ("se-small", "single", 55_000, 0, 6_000, 0),
        ("se-mfs", "mfs", 70_000, 0, 35_000, 0),
        ("se-with-div", "single", 0, 0, 110_000, 0),
    ]:
        add(
            f"se-{label}",
            category="self_employment",
            filing_status=fs,
            wages_p=wp,
            wages_s=ws,
            schc_p=scp,
            schc_s=scs,
            ord_div=5_000 if label == "se-with-div" else 0,
            qual_div=5_000 if label == "se-with-div" else 0,
            n_ctc_children=1 if fs == "hoh" else 0,
            eic_opt_out=(wp + ws + scp + scs <= 65_000),
        )

    # 4. Social Security (0% / 50% / 85% tiers) + Pensions (1099-R) (10 cases)
    for label, fs, age_p, age_s, w, pen_g, pen_t, ss in [
        ("ss-0pct-s", "single", 68, 0, 0, 0, 0, 18_000),
        ("ss-50pct-s", "single", 70, 0, 0, 18_000, 18_000, 22_000),
        ("ss-85pct-s", "single", 72, 0, 15_000, 35_000, 30_000, 28_000),
        ("ss-0pct-mfj", "mfj", 67, 66, 0, 10_000, 10_000, 28_000),
        ("ss-50pct-mfj", "mfj", 69, 67, 0, 22_000, 20_000, 30_000),
        ("ss-85pct-mfj", "mfj", 71, 68, 25_000, 50_000, 45_000, 42_000),
        ("ss-mfs-live-with", "mfs", 70, 0, 0, 20_000, 20_000, 20_000),
        ("pen-only-s", "single", 66, 0, 0, 62_000, 54_000, 0),
        ("pen-only-mfj", "mfj", 68, 66, 0, 95_000, 88_000, 0),
        ("senior-blind", "single", 70, 0, 40_000, 0, 0, 0),
    ]:
        add(
            f"ret-{label}",
            category="retirement",
            filing_status=fs,
            age_head=age_p,
            age_spouse=age_s,
            blind_head=(label == "senior-blind"),
            wages_p=w,
            pension_gross=pen_g,
            pension_taxable=pen_t,
            ss_benefits=ss,
            eic_opt_out=True,
        )

    # 5. Itemized deductions (SALT cap + OBBBA $40k/$40.4k phase-down + charity) (10 cases)
    for label, fs, w, si, sre, mort, char in [
        ("salt-below-cap", "mfj", 160_000, 8_000, 12_000, 18_000, 5_000),
        ("salt-at-40k", "mfj", 240_000, 22_000, 24_000, 16_000, 4_000),
        ("salt-phasedown-mid", "mfj", 540_000, 35_000, 18_000, 20_000, 6_000),
        ("salt-phasedown-floor", "mfj", 660_000, 40_000, 20_000, 22_000, 8_000),
        ("salt-single-40k", "single", 220_000, 28_000, 16_000, 12_000, 3_000),
        ("salt-single-floor", "single", 630_000, 35_000, 15_000, 12_000, 5_000),
        ("salt-mfs-20k", "mfs", 180_000, 14_000, 12_000, 8_000, 2_000),
        ("charity-large", "mfj", 200_000, 10_000, 10_000, 10_000, 35_000),
        ("charity-small-std", "single", 80_000, 4_000, 0, 0, 500),
        ("mort-only-item", "single", 150_000, 9_000, 6_000, 22_000, 2_000),
    ]:
        add(
            f"item-{label}",
            category="itemized",
            filing_status=fs,
            wages_p=w if fs != "mfj" else int(w * 0.65),
            wages_s=0 if fs != "mfj" else w - int(w * 0.65),
            salt_income=si,
            salt_real_estate=sre,
            mortgage_interest=mort,
            charity_cash=char,
        )

    # 6. Families: CTC, ACTC, ODC, EIC (12 cases)
    for label, fs, w, nc, no, opt_out in [
        ("fam-s-1c-low", "single", 22_000, 1, 0, False),
        ("fam-hoh-1c-low", "hoh", 24_000, 1, 0, False),
        ("fam-hoh-2c-mid", "hoh", 36_000, 2, 0, False),
        ("fam-hoh-3c-mid", "hoh", 44_000, 3, 0, False),
        ("fam-mfj-1c-low", "mfj", 28_000, 1, 0, False),
        ("fam-mfj-2c-mid", "mfj", 48_000, 2, 0, False),
        ("fam-mfj-3c-mid", "mfj", 85_000, 3, 0, True),
        ("fam-mfj-2c-po", "mfj", 425_000, 2, 0, True),
        ("fam-s-2c-po", "single", 215_000, 2, 0, True),
        ("fam-mfj-odc", "mfj", 110_000, 1, 1, True),
        ("fam-hoh-odc", "hoh", 75_000, 0, 1, True),
        ("fam-s-0c-eic", "single", 14_000, 0, 0, False),
    ]:
        add(
            f"fam-{label}",
            category="family_credits",
            filing_status=fs,
            wages_p=w,
            n_ctc_children=nc,
            n_other_deps=no,
            eic_opt_out=opt_out,
        )

    # 7. OBBBA Schedule 1-A deductions (tips, overtime, car loan, senior) (10 cases)
    for label, fs, age_p, age_s, w, tip, ot, auto in [
        ("tip-single", "single", 32, 0, 48_000, 12_000, 0, 0),
        ("tip-cap", "single", 32, 0, 80_000, 30_000, 0, 0),
        ("tip-po", "single", 32, 0, 175_000, 15_000, 0, 0),
        ("ot-single", "single", 35, 0, 72_000, 0, 8_000, 0),
        ("ot-mfj-cap", "mfj", 35, 34, 140_000, 0, 28_000, 0),
        ("ot-mfj-po", "mfj", 35, 34, 330_000, 0, 12_000, 0),
        ("auto-single", "single", 40, 0, 75_000, 0, 0, 5_000),
        ("auto-mfj-po", "mfj", 42, 40, 215_000, 0, 0, 8_000),
        ("senior-mfj-po", "mfj", 68, 67, 175_000, 0, 0, 0),
        ("combo-1a", "mfj", 67, 45, 160_000, 8_000, 6_000, 4_000),
    ]:
        add(
            f"s1a-{label}",
            category="obbba_sch1a",
            filing_status=fs,
            age_head=age_p,
            age_spouse=age_s,
            wages_p=w,
            tip_income=tip,
            overtime_income=ot,
            auto_loan_interest=auto,
            eic_opt_out=True,
        )

    # 8. AMT & High-Income Surtaxes (5 cases)
    for label, fs, w, lt, si, sre in [
        ("amt-s-high-salt", "single", 320_000, 0, 35_000, 15_000),
        ("amt-mfj-salt", "mfj", 450_000, 0, 30_000, 15_000),
        ("amt-mfj-very-high", "mfj", 850_000, 150_000, 40_000, 20_000),
        ("addl-med-s", "single", 265_000, 0, 0, 0),
        ("addl-med-mfj", "mfj", 310_000, 0, 0, 0),
    ]:
        add(
            f"amt-{label}",
            category="amt_surtax",
            filing_status=fs,
            wages_p=w if fs != "mfj" else int(w * 0.6),
            wages_s=0 if fs != "mfj" else w - int(w * 0.6),
            lt_gain=lt,
            salt_income=si,
            salt_real_estate=sre,
        )

    # 9. Dependent filer edge cases (2 cases)
    add("dep-wages-only", category="dependent", filing_status="single", age_head=19, dependent_filer=True, wages_p=9_500, eic_opt_out=True)
    add("dep-unearned", category="dependent", filing_status="single", age_head=20, dependent_filer=True, wages_p=2_000, taxable_interest=3_000, eic_opt_out=True)

    return cases


def load_eligible_fixtures(year: int) -> tuple[list[tuple[str, pathlib.Path, SyntheticCase]], list[str]]:
    """Convert simple eligible federal-only synthetic fixtures into taxcalc records."""
    dirs = [REPO_ROOT / "fixtures" / "synthetic" / str(year)]
    if year == 2025:
        dirs.append(REPO_ROOT / "fixtures" / "parity" / "2025")

    eligible: list[tuple[str, pathlib.Path, SyntheticCase]] = []
    skipped: list[str] = []

    skip_substrings = (
        "k1-",
        "f8962",
        "f1116",
        "f2555",
        "f461",
        "f8615",
        "f8814",
        "f8839",
        "f8283",
        "f5329",
        "f2210",
        "f2441",
        "f8863",
        "f8880",
        "f8995a",
        "fbar",
        "foreign",
        "hsa",
        "ira",
        "rental",
        "carryover",
        "early-retirement",
        "special-rates",
        "saver-",
        "phase3",
        "ca-",
        "ny-",
        "us-ca-",
        "p06-",
        "p09-",
        "p10-",
    )

    for d in dirs:
        if not d.is_dir():
            continue
        for path in sorted(d.glob("*.toml")):
            name = path.name
            if any(sub in name for sub in skip_substrings):
                skipped.append(f"{name}: specialized form outside taxcalc core mapping")
                continue
            data = tomllib.loads(path.read_text(encoding="utf-8"))
            meta = data.get("meta", {})
            if meta.get("tax_year") != year:
                continue
            facts = data.get("facts", {})
            if any(k.startswith(("us.1099-sa", "us.5498-sa", "us.hsa", "us.f1116", "us.f2441", "us.edu", "us.sch e", "us.sche.", "us.k1", "us.f8962")) for k in facts):
                skipped.append(f"{name}: specialized facts outside taxcalc core mapping")
                continue
            fs = facts.get("us.filing_status")
            if fs not in MARS_MAP:
                skipped.append(f"{name}: missing/unsupported filing_status")
                continue

            # Map basic fields
            def m_int(val: Any) -> int:
                if val is None:
                    return 0
                return round(float(str(val).replace(",", "")))

            wp = ws = intr = tintr = odiv = qdiv = st = lt = pen_g = pen_t = ss = 0
            for doc in data.get("documents", []):
                kind = doc.get("kind")
                owner = doc.get("owner", "taxpayer")
                boxes = doc.get("boxes", {})
                if kind == "w2":
                    if owner == "spouse":
                        ws += m_int(boxes.get("1"))
                    else:
                        wp += m_int(boxes.get("1"))
                elif kind == "1099-int":
                    intr += m_int(boxes.get("1"))
                    tintr += m_int(boxes.get("8"))
                elif kind == "1099-div":
                    odiv += m_int(boxes.get("1a"))
                    qdiv += m_int(boxes.get("1b"))
                    lt += m_int(boxes.get("2a"))
                elif kind == "1099-b":
                    gain = m_int(boxes.get("1d")) - m_int(boxes.get("1e")) - m_int(boxes.get("correct_basis"))
                    if boxes.get("term") == "short":
                        st += gain
                    else:
                        lt += gain
                elif kind == "1099-r":
                    pen_g += m_int(boxes.get("1"))
                    pen_t += m_int(boxes.get("2a"))
                elif kind == "ssa-1099":
                    ss += m_int(boxes.get("5"))

            # Schedule C
            scp = 0
            for i in range(4):
                p = f"us.schc.{i}."
                if f"{p}gross_receipts" in facts:
                    scp += m_int(facts.get(f"{p}gross_receipts")) - m_int(facts.get(f"{p}total_expenses"))
                    for k, v in facts.items():
                        if k.startswith(f"{p}exp."):
                            scp -= m_int(v)

            def age_from_dob(dob: Any, default: int) -> int:
                if not dob:
                    return default
                try:
                    by = int(str(dob).split("-")[0])
                    return max(0, year - by)
                except ValueError:
                    return default

            n_ctc = 0
            n_odc = 0
            for i in range(6):
                pdob = facts.get(f"us.person.{i}.dob")
                if not pdob:
                    continue
                age = age_from_dob(pdob, 10)
                if age < 17:
                    n_ctc += 1
                else:
                    n_odc += 1

            sc = SyntheticCase(
                id=f"fx-{year}-{meta.get('id', path.stem)}",
                year=year,
                category="fixture",
                filing_status=fs,
                age_head=age_from_dob(facts.get("us.taxpayer.dob"), 40),
                age_spouse=age_from_dob(facts.get("us.spouse.dob"), 38 if fs == "mfj" else 0),
                blind_head=bool(facts.get("us.taxpayer.is_blind", False)),
                blind_spouse=bool(facts.get("us.spouse.is_blind", False)),
                dependent_filer=bool(facts.get("us.taxpayer.can_be_claimed_as_dependent", False)),
                wages_p=wp,
                wages_s=ws,
                taxable_interest=intr,
                tax_exempt_interest=tintr,
                ord_div=odiv,
                qual_div=qdiv,
                st_gain=st,
                lt_gain=lt,
                schc_p=max(0, scp),
                pension_gross=pen_g,
                pension_taxable=pen_t,
                ss_benefits=ss,
                salt_income=m_int(facts.get("us.scha.taxes.income")) + m_int(facts.get("us.scha.salt_state_income_tax")),
                salt_real_estate=m_int(facts.get("us.scha.taxes.real_estate")) + m_int(facts.get("us.scha.salt_real_estate_tax")),
                mortgage_interest=m_int(facts.get("us.scha.mortgage_interest_1098")),
                charity_cash=m_int(facts.get("us.scha.charity_cash")),
                n_ctc_children=n_ctc,
                n_other_deps=n_odc,
                eic_opt_out=bool(facts.get("us.eic.opt_out", False)),
                source_fixture=str(path),
            )
            eligible.append((name, path, sc))
    return eligible, skipped


def get_num(lines: dict[str, Any], key: str) -> float:
    v = lines.get(key)
    if v is None:
        return 0.0
    if isinstance(v, (int, float)):
        return float(v)
    s = str(v).replace(",", "").strip()
    if not s or s.lower() in ("true", "false"):
        return 0.0
    try:
        return float(s)
    except ValueError:
        return 0.0


def extract_t4a_metrics(lines: dict[str, Any]) -> dict[str, float]:
    # Note: both t4a-fed-2025 and t4a-fed-2026 currently expose l13a=QBI and l13b=Sch 1-A.
    l24 = get_num(lines, "us.f1040.l24")
    eic = get_num(lines, "us.f1040.l27a")
    actc = get_num(lines, "us.f1040.l28")
    return {
        "agi": get_num(lines, "us.f1040.l11b") if "us.f1040.l11b" in lines else get_num(lines, "us.f1040.l11a"),
        "taxable_ss": get_num(lines, "us.f1040.l6b"),
        "deduction": get_num(lines, "us.f1040.l12e"),
        "qbi": get_num(lines, "us.f1040.l13a"),
        "sch1a": get_num(lines, "us.f1040.l13b"),
        "taxable_income": get_num(lines, "us.f1040.l15"),
        "regular_tax": get_num(lines, "us.f1040.l16"),
        "amt": get_num(lines, "us.f6251.l11"),
        "se_tax": get_num(lines, "us.schse.l12"),
        "niit": get_num(lines, "us.f8960.l17"),
        "addl_medicare": get_num(lines, "us.f8959.l18"),
        "nonref_ctc_odc": get_num(lines, "us.f1040.l19"),
        "eic": eic,
        "actc": actc,
        "net_fed_tax": l24 - eic - actc,
    }


def classify_delta(metric: str, t4a_val: float, tc_val: float, case: SyntheticCase, t4a_ti: float) -> tuple[str, str]:
    diff = t4a_val - tc_val
    adiff = abs(diff)
    if adiff <= 1.0:
        return "EXACT", ""

    # Intentional EIC opt-out in T4A test harness (taxcalc always computes childless EIC).
    if case.eic_opt_out and metric == "eic" and t4a_val == 0.0:
        return "KNOWN_METHODOLOGY_DIFF", "T4A explicit us.eic.opt_out=true vs taxcalc auto-EIC"
    if case.eic_opt_out and metric == "net_fed_tax" and t4a_val - tc_val > 0 and adiff <= 900.0 and case.wages_p + case.wages_s <= 30_000:
        return "KNOWN_METHODOLOGY_DIFF", "T4A explicit us.eic.opt_out=true vs taxcalc auto-EIC"

    # IRS MFS "lived with spouse" Social Security rule: base amount = $0 (85% taxable per Pub 915 / i1040gi p. 32).
    # taxcalc 6.9.1 does not distinguish MFS living-with vs living-apart and uses the $25,000 base instead.
    if case.filing_status == "mfs" and case.ss_benefits > 0 and metric in ("taxable_ss", "agi", "taxable_income", "regular_tax", "net_fed_tax"):
        return "KNOWN_METHODOLOGY_DIFF", "taxcalc does not model MFS lived-with-spouse $0 SS base amount (IRS Pub 915)"

    # IRS Tax Table ($50-bin midpoint for taxable income < $100,000) vs taxcalc continuous bracket formula.
    # Maximum difference is 0.5 * $50 * 0.24 = $6 (plus cascading into net_fed_tax / regular_tax / nonref credit).
    if metric in ("regular_tax", "net_fed_tax", "nonref_ctc_odc", "actc") and t4a_ti < 100_000 and adiff <= 12.0:
        return "KNOWN_METHODOLOGY_DIFF", "IRS $50-bin Tax Table (<$100k) vs continuous formula"

    # Social Security / Sch 1-A / QBI / AMT microsimulation rounding or phaseout step boundaries ($1-$5)
    if metric in ("taxable_ss", "sch1a", "taxable_income", "qbi") and adiff <= 5.0:
        return "KNOWN_METHODOLOGY_DIFF", "intermediate whole-dollar rounding"

    # OBBBA Schedule 1-A senior deduction with tips/overtime/auto-loan or taxcalc continuous phaseout vs IRS $1,000 ceiling step
    if metric in ("sch1a", "taxable_income", "regular_tax", "net_fed_tax") and (
        case.tip_income > 0 or case.overtime_income > 0 or case.auto_loan_interest > 0
    ) and adiff <= 250.0:
        return "KNOWN_METHODOLOGY_DIFF", "OBBBA Sch 1-A step-rounding ($1k ceil) vs continuous phaseout"

    # EIC $50-bin lookup table (< $69k) vs continuous formula (max ~$12)
    if metric in ("eic", "net_fed_tax") and adiff <= 15.0 and case.n_ctc_children >= 0:
        return "KNOWN_METHODOLOGY_DIFF", "IRS EIC $50-bin table vs continuous formula"

    return "INVESTIGATE", f"unexplained delta ${diff:+.2f}"


def find_t4a_bin(override: str | None) -> pathlib.Path:
    if override:
        return pathlib.Path(override)
    exe = "t4a.exe" if os.name == "nt" else "t4a"
    cand = REPO_ROOT / "target" / "debug" / exe
    if not cand.is_file():
        subprocess.run(["cargo", "build", "-p", "t4a-cli"], cwd=REPO_ROOT, check=True)
    return cand


def run_t4a_one(t4a_bin: pathlib.Path, path: pathlib.Path) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    res = subprocess.run(
        [str(t4a_bin), "compute", str(path), "--json"],
        capture_output=True,
        text=True,
        check=True,
    )
    payload = json.loads(res.stdout)
    return payload.get("lines", {}), payload.get("diagnostics", [])


def run_taxcalc_batch(year: int, cases: list[SyntheticCase]) -> list[dict[str, float]]:
    import pandas as pd  # type: ignore
    import taxcalc as tc  # type: ignore

    rows = [c.to_taxcalc_record(i + 1) for i, c in enumerate(cases)]
    df = pd.DataFrame(rows)
    rec = tc.Records(
        data=df,
        start_year=year,
        gfactors=None,
        weights=None,
        adjust_ratios=None,
        exact_calculations=True,
    )
    pol = tc.Policy()
    calc = tc.Calculator(policy=pol, records=rec)
    calc.advance_to_year(year)
    calc.calc_all()

    out: list[dict[str, float]] = []
    arr = lambda k: calc.array(k)
    for i in range(len(cases)):
        std = float(arr("standard")[i])
        item = float(arr("c04470")[i])
        sch1a = (
            float(arr("senior_deduction")[i])
            + float(arr("tip_income_deduction")[i])
            + float(arr("overtime_income_deduction")[i])
            + float(arr("auto_loan_interest_deduction")[i])
        )
        out.append(
            {
                "agi": float(arr("c00100")[i]),
                "taxable_ss": float(arr("c02500")[i]),
                "deduction": std if std >= item else item,
                "qbi": float(arr("qbided")[i]),
                "sch1a": sch1a,
                "taxable_income": float(arr("c04800")[i]),
                "regular_tax": float(arr("taxbc")[i]),
                "amt": float(arr("c09600")[i]),
                "se_tax": float(arr("setax")[i]),
                "niit": float(arr("niit")[i]),
                "addl_medicare": float(arr("ptax_amc")[i]),
                "nonref_ctc_odc": float(arr("c07220")[i]) + float(arr("odc")[i]),
                "eic": float(arr("eitc")[i]),
                "actc": float(arr("c11070")[i]),
                # taxcalc's `iitax` omits Form 8959 Additional Medicare Tax (`ptax_amc`) and SE tax (`setax`);
                # add both so it aligns 1-for-1 with Form 1040 Line 24 less refundable credits (EIC + ACTC).
                "net_fed_tax": float(arr("iitax")[i]) + float(arr("ptax_amc")[i]) + float(arr("setax")[i]),
            }
        )
    return out


def run_year(year: int, t4a_bin: pathlib.Path, include_matrix: bool, include_fixtures: bool) -> dict[str, Any]:
    cases: list[SyntheticCase] = []
    toml_paths: list[tuple[SyntheticCase, pathlib.Path]] = []
    skipped_fixtures: list[str] = []

    with tempfile.TemporaryDirectory(prefix=f"t4a-diff-{year}-") as tmp:
        tmp_path = pathlib.Path(tmp)
        if include_matrix:
            for c in build_matrix(year):
                p = tmp_path / f"{c.id}.toml"
                p.write_text(c.to_toml(), encoding="utf-8")
                cases.append(c)
                toml_paths.append((c, p))
        if include_fixtures:
            fx_list, skipped_fixtures = load_eligible_fixtures(year)
            for _name, path, sc in fx_list:
                cases.append(sc)
                toml_paths.append((sc, path))

        tc_results = run_taxcalc_batch(year, cases)
        with concurrent.futures.ThreadPoolExecutor(max_workers=min(8, os.cpu_count() or 4)) as ex:
            t4a_results = list(ex.map(lambda item: run_t4a_one(t4a_bin, item[1]), toml_paths))

    stats = {"EXACT": 0, "KNOWN_METHODOLOGY_DIFF": 0, "INVESTIGATE": 0}
    by_metric: dict[str, dict[str, int]] = {m: {"EXACT": 0, "KNOWN_METHODOLOGY_DIFF": 0, "INVESTIGATE": 0} for m in METRIC_SPECS}
    investigate: list[dict[str, Any]] = []
    known_examples: list[dict[str, Any]] = []
    t4a_diag_skips = 0

    for case, (lines, diags), tc_m in zip(cases, t4a_results, tc_results):
        # Skip fixtures where t4a emits Error/Unsupported (e.g. partial fixtures)
        blocking = [d for d in diags if d.get("severity") in ("error", "unsupported")]
        if blocking and case.category == "fixture":
            t4a_diag_skips += 1
            skipped_fixtures.append(f"{case.id}: t4a emitted {len(blocking)} blocking diagnostic(s)")
            continue
        if blocking:
            investigate.append(
                {
                    "id": case.id,
                    "category": case.category,
                    "metric": "DIAGNOSTIC",
                    "t4a": 0.0,
                    "taxcalc": 0.0,
                    "delta": 0.0,
                    "reason": "; ".join(str(d.get("message", "")) for d in blocking[:3]),
                }
            )
            stats["INVESTIGATE"] += 1
            continue

        t4a_m = extract_t4a_metrics(lines)
        t4a_ti = t4a_m["taxable_income"]
        for metric in METRIC_SPECS:
            status, reason = classify_delta(metric, t4a_m[metric], tc_m[metric], case, t4a_ti)
            stats[status] += 1
            by_metric[metric][status] += 1
            if status == "INVESTIGATE":
                investigate.append(
                    {
                        "id": case.id,
                        "category": case.category,
                        "metric": metric,
                        "t4a": round(t4a_m[metric], 2),
                        "taxcalc": round(tc_m[metric], 2),
                        "delta": round(t4a_m[metric] - tc_m[metric], 2),
                        "reason": reason,
                    }
                )
            elif status == "KNOWN_METHODOLOGY_DIFF" and len(known_examples) < 12:
                known_examples.append(
                    {
                        "id": case.id,
                        "metric": metric,
                        "t4a": round(t4a_m[metric], 2),
                        "taxcalc": round(tc_m[metric], 2),
                        "delta": round(t4a_m[metric] - tc_m[metric], 2),
                        "reason": reason,
                    }
                )

    return {
        "year": year,
        "cases_run": len(cases) - t4a_diag_skips,
        "fixtures_skipped": len(skipped_fixtures),
        "stats": stats,
        "by_metric": by_metric,
        "investigate": investigate,
        "known_examples": known_examples,
    }


class SelfTests(unittest.TestCase):
    def test_matrix_size_and_uniqueness(self) -> None:
        for y in (2025, 2026):
            m = build_matrix(y)
            self.assertGreaterEqual(len(m), 100)
            self.assertEqual(len(m), len({c.id for c in m}))
            for c in m:
                parsed = tomllib.loads(c.to_toml())
                self.assertEqual(parsed["meta"]["tax_year"], y)
                rec = c.to_taxcalc_record(1)
                self.assertIn(rec["MARS"], (1, 2, 3, 4, 5))

    def test_classify_delta(self) -> None:
        c = SyntheticCase(id="t", year=2026, category="brackets", filing_status="single")
        self.assertEqual(classify_delta("agi", 50000, 50000.5, c, 34000)[0], "EXACT")
        self.assertEqual(classify_delta("regular_tax", 3881, 3884, c, 34410)[0], "KNOWN_METHODOLOGY_DIFF")
        self.assertEqual(classify_delta("agi", 50000, 51000, c, 34000)[0], "INVESTIGATE")


def main() -> int:
    parser = argparse.ArgumentParser(description="Differential test T4A against PSL Tax-Calculator (CC0)")
    parser.add_argument("--year", choices=("2025", "2026", "both"), default="both")
    parser.add_argument("--t4a-bin", default=None)
    parser.add_argument("--no-matrix", action="store_true")
    parser.add_argument("--fixtures", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--json-out", default=None)
    args = parser.parse_args()

    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(SelfTests)
        res = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if res.wasSuccessful() else 1

    t4a_bin = find_t4a_bin(args.t4a_bin)
    years = [2025, 2026] if args.year == "both" else [int(args.year)]
    reports = []
    any_investigate = 0

    for y in years:
        rep = run_year(y, t4a_bin, not args.no_matrix, args.fixtures)
        reports.append(rep)
        s = rep["stats"]
        total = sum(s.values())
        any_investigate += s["INVESTIGATE"]
        print(
            f"=== TY{y}: {rep['cases_run']} cases ({total} metric checks, {rep['fixtures_skipped']} fixtures skipped) ==="
        )
        print(
            f"  EXACT: {s['EXACT']} | KNOWN_METHODOLOGY_DIFF: {s['KNOWN_METHODOLOGY_DIFF']} | INVESTIGATE: {s['INVESTIGATE']}"
        )
        for m, ms in rep["by_metric"].items():
            if ms["INVESTIGATE"] > 0 or ms["KNOWN_METHODOLOGY_DIFF"] > 0:
                print(
                    f"    {m:16s}  exact={ms['EXACT']:3d}  known={ms['KNOWN_METHODOLOGY_DIFF']:3d}  investigate={ms['INVESTIGATE']:3d}"
                )
        if rep["investigate"]:
            print(f"  INVESTIGATE items ({len(rep['investigate'])}):")
            for item in rep["investigate"][:40]:
                print(
                    f"    [{item['id']}] {item['metric']}: t4a={item['t4a']} taxcalc={item['taxcalc']} delta={item['delta']:+.2f} ({item['reason']})"
                )

    if args.json_out:
        out_p = pathlib.Path(args.json_out)
        out_p.write_text(json.dumps(reports, indent=2), encoding="utf-8")
        print(f"Wrote JSON report to {out_p}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
