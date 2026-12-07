# Copyright (c) 2026 Torviello.
"""T-CUST-1: every candidate forward variant matches the plain model on the bench corpus."""

from __future__ import annotations

import pytest
import torch
from benchlib.variants import CORPUS_SIZE, build_variants, corpus_inputs, max_rel_err, parity_gate

T_PARITY_REL = 5e-5


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    return build_variants(tmp_path_factory.mktemp("variants"))


def test_the_corpus_has_twelve_real_images() -> None:
    images = corpus_inputs()
    assert len(images) == CORPUS_SIZE == 12
    assert all(x.shape == (1, 3, 224, 224) and x.dtype == torch.float32 for x in images)


def test_max_rel_err_is_zero_for_equal_and_sees_a_perturbation() -> None:
    a = torch.linspace(-3, 3, 1000)
    assert max_rel_err(a, a.clone()) == 0.0
    b = a.clone()
    b[7] += 1e-3
    assert max_rel_err(b, a) > T_PARITY_REL


def test_t_cust_1_each_variant_is_within_relative_5e_5_of_plain(built) -> None:
    variants, unsupported = built
    assert "plain" in variants and "cl_frozen_ofi" in variants
    errs = parity_gate(variants, corpus_inputs())
    assert set(errs) == set(variants) - {"plain"}
    assert all(e <= T_PARITY_REL for e in errs.values()), errs
    assert all(isinstance(reason, str) and reason for reason in unsupported.values())


def test_f1_a_perturbed_variant_is_rejected_by_the_gate(built) -> None:
    variants, _ = built
    plain = variants["plain"]
    broken = {"plain": plain, "broken": lambda x: plain(x) * (1 + 1e-3)}
    assert parity_gate(broken, corpus_inputs())["broken"] > T_PARITY_REL
