-- Zero-axiom external definitions for `t4a_tax_kernel`.
-- Bridges every `t4a_money_core` symbol directly to the verified Aeneas-extracted
-- definitions in `T4aMoneyCore` (zero `axiom`, zero `sorry`, zero `admit`).
module
public import Aeneas
public import T4aMoneyCore
public import T4aTaxKernel.Types
@[expose] public section
open Aeneas Aeneas.Std Result ControlFlow Error
set_option linter.dupNamespace false
set_option linter.hashCommand false
set_option linter.unusedVariables false
set_option linter.style.whitespace false
set_option linter.style.setOption false
set_option linter.style.longLine false
set_option linter.internalConstructors false

set_option maxHeartbeats 1000000
set_option maxRecDepth 2048

namespace t4a_tax_kernel

/-- Convert `t4a_tax_kernel`'s structural copy of `ExactRate` to `T4aMoneyCore`'s `ExactRate`. -/
@[reducible]
def toCoreRate (r : t4a_money_core.ExactRate) : _root_.t4a_money_core.ExactRate :=
  { num := r.num, den := r.den }

/-- Convert `T4aMoneyCore`'s `ExactRate` back to `t4a_tax_kernel`'s structural copy. -/
@[reducible]
def fromCoreRate (r : _root_.t4a_money_core.ExactRate) : t4a_money_core.ExactRate :=
  { num := r.num, den := r.den }

def Bool.Insts.CoreCmpPartialEqBool.ne (a b : Bool) : Result Bool :=
  ok (a != b)

def core.option.Option.Insts.CoreFmtDebug.fmt
  {T : Type _} (fmtDebugInst : core.fmt.Debug T)
  (_self : Option T) (f : core.fmt.Formatter) :
  Result ((core.result.Result Unit core.fmt.Error) × core.fmt.Formatter) :=
  ok (core.result.Result.Ok (), f)

def core.option.Option.Insts.CoreCmpPartialEqOption.eq
  {T : Type _} (cmpPartialEqInst : core.cmp.PartialEq T T)
  (a b : Option T) : Result Bool :=
  match a, b with
  | none, none => ok true
  | some x, some y => cmpPartialEqInst.eq x y
  | _, _ => ok false

def t4a_money_core.ExactRate.Insts.CoreFmtDebug.fmt
  (_self : t4a_money_core.ExactRate) (f : core.fmt.Formatter) :
  Result ((core.result.Result Unit core.fmt.Error) × core.fmt.Formatter) :=
  ok (core.result.Result.Ok (), f)

def t4a_money_core.ExactRate.Insts.CoreCmpPartialEqExactRate.eq
  (a b : t4a_money_core.ExactRate) : Result Bool :=
  _root_.t4a_money_core.ExactRate.Insts.CoreCmpPartialEqExactRate.eq
    (toCoreRate a) (toCoreRate b)

def t4a_money_core.ExactRate.ZERO : Result t4a_money_core.ExactRate :=
  ok (fromCoreRate _root_.t4a_money_core.ExactRate.ZERO)

def t4a_money_core.ExactRate.ONE : Result t4a_money_core.ExactRate :=
  ok (fromCoreRate _root_.t4a_money_core.ExactRate.ONE)

def t4a_money_core.abs_i64 (x : Std.I64) : Result Std.I64 :=
  _root_.t4a_money_core.abs_i64 x

def t4a_money_core.non_negative_cents (cents : Std.I64) : Result Std.I64 :=
  _root_.t4a_money_core.non_negative_cents cents

def t4a_money_core.round_dollars_cents (cents : Std.I64) : Result Std.I64 :=
  _root_.t4a_money_core.round_dollars_cents cents

def t4a_money_core.mul_rate_cents
  (cents : Std.I64) (rate : t4a_money_core.ExactRate) : Result Std.I64 :=
  _root_.t4a_money_core.mul_rate_cents cents (toCoreRate rate)

def t4a_money_core.mul_rate_dollars_cents
  (cents : Std.I64) (rate : t4a_money_core.ExactRate) : Result Std.I64 :=
  _root_.t4a_money_core.mul_rate_dollars_cents cents (toCoreRate rate)

def t4a_money_core.div_rate_ceil_dollars_cents
  (cents : Std.I64) (rate : t4a_money_core.ExactRate) : Result (Option Std.I64) :=
  _root_.t4a_money_core.div_rate_ceil_dollars_cents cents (toCoreRate rate)

def t4a_money_core.normalize_rate
  (num den : Std.I128) : Result t4a_money_core.ExactRate := do
  let r ← _root_.t4a_money_core.normalize_rate num den
  ok (fromCoreRate r)

def t4a_money_core.pow10_i128 (places : Std.U32) : Result Std.I128 :=
  _root_.t4a_money_core.pow10_i128 places

def t4a_money_core.round_rate_places
  (rate : t4a_money_core.ExactRate) (places : Std.U32) :
  Result t4a_money_core.ExactRate := do
  let r ← _root_.t4a_money_core.round_rate_places (toCoreRate rate) places
  ok (fromCoreRate r)

def t4a_money_core.clamp_unit_rate
  (rate : t4a_money_core.ExactRate) : Result t4a_money_core.ExactRate := do
  let r ← _root_.t4a_money_core.clamp_unit_rate (toCoreRate rate)
  ok (fromCoreRate r)

def t4a_money_core.mul_rates
  (a b : t4a_money_core.ExactRate) : Result t4a_money_core.ExactRate := do
  let r ← _root_.t4a_money_core.mul_rates (toCoreRate a) (toCoreRate b)
  ok (fromCoreRate r)

def t4a_money_core.cmp_rates
  (a b : t4a_money_core.ExactRate) : Result Std.I8 :=
  _root_.t4a_money_core.cmp_rates (toCoreRate a) (toCoreRate b)

end t4a_tax_kernel
