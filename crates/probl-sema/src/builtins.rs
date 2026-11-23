//! The built-in functions: names, arities and how they treat distributions.

/// How a built-in treats arguments that are distributions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifting {
    /// Applied to every outcome: `abs(d6 - 4)` is a distribution.
    Lift,
    /// Receives distributions as they are (`mean`, `P`, `print`, …).
    Raw,
}

macro_rules! builtins {
    ($( $(#[$attr:meta])* $variant:ident = $name:literal, $min:literal ..= $max:expr, $lifting:ident, $public:literal; )*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Builtin { $($(#[$attr])* $variant),* }

        impl Builtin {
            pub const ALL: &'static [Builtin] = &[$(Builtin::$variant),*];

            pub fn name(self) -> &'static str {
                match self { $(Builtin::$variant => $name),* }
            }

            /// Minimum and maximum number of arguments (`usize::MAX` for any number).
            pub fn arity(self) -> (usize, usize) {
                match self { $(Builtin::$variant => ($min, $max)),* }
            }

            pub fn lifting(self) -> Lifting {
                match self { $(Builtin::$variant => Lifting::$lifting),* }
            }

            /// Whether programs can call it by name (internal helpers can't).
            pub fn is_public(self) -> bool {
                match self { $(Builtin::$variant => $public),* }
            }
        }
    };
}

const ANY: usize = usize::MAX;

builtins! {
    // Math
    Min = "min", 2..=ANY, Lift, true;
    Max = "max", 2..=ANY, Lift, true;
    Minimum = "minimum", 1..=3, Raw, true;
    Maximum = "maximum", 1..=3, Raw, true;
    Abs = "abs", 1..=1, Lift, true;
    Floor = "floor", 1..=1, Lift, true;
    Ceil = "ceil", 1..=1, Lift, true;
    Trunc = "trunc", 1..=1, Lift, true;
    Round = "round", 1..=2, Lift, true;
    Int = "int", 1..=1, Lift, true;
    Float = "float", 1..=1, Lift, true;
    Sqrt = "sqrt", 1..=1, Lift, true;
    Cbrt = "cbrt", 1..=1, Lift, true;
    Exp = "exp", 1..=1, Lift, true;
    Exp2 = "exp2", 1..=1, Lift, true;
    Ln = "ln", 1..=1, Lift, true;
    Log10 = "log10", 1..=1, Lift, true;
    Log2 = "log2", 1..=1, Lift, true;
    Log1p = "log1p", 1..=1, Lift, true;
    Expm1 = "expm1", 1..=1, Lift, true;
    Sin = "sin", 1..=1, Lift, true;
    Cos = "cos", 1..=1, Lift, true;
    Tan = "tan", 1..=1, Lift, true;
    Asin = "asin", 1..=1, Lift, true;
    Acos = "acos", 1..=1, Lift, true;
    Atan = "atan", 1..=1, Lift, true;
    Atan2 = "atan2", 2..=2, Lift, true;
    Hypot = "hypot", 2..=2, Lift, true;
    Sinh = "sinh", 1..=1, Lift, true;
    Cosh = "cosh", 1..=1, Lift, true;
    Tanh = "tanh", 1..=1, Lift, true;
    Asinh = "asinh", 1..=1, Lift, true;
    Acosh = "acosh", 1..=1, Lift, true;
    Atanh = "atanh", 1..=1, Lift, true;
    BitLength = "bit_length", 1..=1, Lift, true;
    BitAnd = "bit_and", 2..=2, Lift, true;
    BitOr = "bit_or", 2..=2, Lift, true;
    BitXor = "bit_xor", 2..=2, Lift, true;
    BitNot = "bit_not", 1..=1, Lift, true;
    BitCount = "bit_count", 1..=1, Lift, true;
    ILog2 = "ilog2", 1..=1, Lift, true;
    ISqrt = "isqrt", 1..=1, Lift, true;
    Choose = "choose", 2..=2, Lift, true;
    Factorial = "factorial", 1..=1, Lift, true;
    Gcd = "gcd", 2..=2, Lift, true;
    Lcm = "lcm", 2..=2, Lift, true;
    EulerPhi = "euler_phi", 1..=1, Lift, true;
    PrimeFactors = "prime_factors", 1..=1, Lift, true;
    IsPrime = "is_prime", 1..=1, Lift, true;
    IsSquarefree = "is_squarefree", 1..=1, Lift, true;
    Divisors = "divisors", 1..=1, Lift, true;
    Primes = "primes", 1..=2, Lift, true;
    NextPrime = "next_prime", 1..=1, Lift, true;
    PrevPrime = "prev_prime", 1..=1, Lift, true;
    ModPow = "mod_pow", 3..=3, Lift, true;
    ModInverse = "mod_inverse", 2..=2, Lift, true;
    LnGamma = "ln_gamma", 1..=1, Lift, true;
    Erf = "erf", 1..=1, Lift, true;
    Erfc = "erfc", 1..=1, Lift, true;
    Complex = "complex", 1..=2, Lift, true;
    Real = "real", 1..=1, Lift, true;
    Imag = "imag", 1..=1, Lift, true;
    Conj = "conj", 1..=1, Lift, true;
    Abs2 = "abs2", 1..=1, Lift, true;
    Arg = "arg", 1..=1, Lift, true;
    Cis = "cis", 1..=1, Lift, true;
    Clamp = "clamp", 3..=3, Lift, true;
    // Text
    Str = "str", 1..=1, Lift, true;
    Upper = "upper", 1..=1, Lift, true;
    Lower = "lower", 1..=1, Lift, true;
    Trim = "trim", 1..=2, Lift, true;
    TrimStart = "trim_start", 1..=2, Lift, true;
    TrimEnd = "trim_end", 1..=2, Lift, true;
    StartsWith = "starts_with", 2..=2, Lift, true;
    EndsWith = "ends_with", 2..=2, Lift, true;
    Chars = "chars", 1..=1, Lift, true;
    Split = "split", 2..=2, Lift, true;
    Join = "join", 2..=2, Lift, true;
    Print = "print", 0..=ANY, Raw, true;
    // Collections
    Len = "len", 1..=1, Lift, true;
    Slice = "slice", 2..=3, Lift, true;
    Combinations = "combinations", 2..=2, Lift, true;
    Sum = "sum", 1..=1, Lift, true;
    Count = "count", 1..=2, Lift, true;
    Any = "any", 2..=2, Lift, true;
    Map = "map", 2..=2, Lift, true;
    Filter = "filter", 2..=2, Lift, true;
    Reduce = "reduce", 2..=3, Lift, true;
    Sort = "sort", 1..=2, Lift, true;
    SortDesc = "sort_desc", 1..=2, Lift, true;
    Reverse = "reverse", 1..=1, Lift, true;
    Keys = "keys", 1..=1, Lift, true;
    Values = "values", 1..=1, Lift, true;
    Get = "get", 2..=3, Lift, true;
    Contains = "contains", 2..=2, Lift, true;
    Highest = "highest", 2..=3, Lift, true;
    Lowest = "lowest", 2..=3, Lift, true;
    Enumerate = "enumerate", 1..=1, Lift, true;
    Zip = "zip", 2..=2, Lift, true;
    // Mutating methods; lowering turns `xs.push(v)` into `xs = push(xs, v)`.
    Push = "push", 2..=2, Lift, true;
    Insert = "insert", 3..=3, Lift, true;
    Remove = "remove", 2..=2, Lift, true;
    Pop = "pop", 1..=1, Lift, true;
    Take = "take", 1..=2, Raw, true;
    // Distributions
    Bernoulli = "bernoulli", 1..=1, Lift, true;
    OneOf = "one_of", 1..=1, Lift, true;
    Binomial = "binomial", 2..=2, Lift, true;
    Poisson = "poisson", 1..=1, Lift, true;
    Geometric = "geometric", 1..=1, Lift, true;
    Roll = "roll", 2..=2, Raw, true;
    Bag = "bag", 0..=ANY, Raw, true;
    List = "list", 0..=ANY, Raw, true;
    Set = "set", 0..=ANY, Raw, true;
    Normal = "normal", 2..=2, Lift, true;
    MultivariateNormal = "multivariate_normal", 2..=2, Raw, true;
    Lognormal = "lognormal", 2..=2, Lift, true;
    Uniform = "uniform", 2..=2, Lift, true;
    Beta = "beta", 2..=2, Lift, true;
    Gamma = "gamma", 2..=2, Lift, true;
    Exponential = "exponential", 1..=1, Lift, true;
    Triangular = "triangular", 3..=3, Lift, true;
    Pert = "pert", 3..=3, Lift, true;
    Estimate90 = "estimate90", 2..=2, Lift, true;
    Estimate = "estimate", 3..=3, Lift, true;
    NormalEstimate90 = "normal_estimate90", 2..=2, Lift, true;
    NormalEstimate = "normal_estimate", 3..=3, Lift, true;
    Mixture = "mixture", 1..=1, Raw, true;
    Truncate = "truncate", 3..=3, Raw, true;
    Bins = "bins", 2..=2, Raw, true;
    // Questions about distributions
    P = "P", 1..=1, Raw, true;
    Mean = "mean", 1..=1, Raw, true;
    Sd = "sd", 1..=1, Raw, true;
    Variance = "variance", 1..=1, Raw, true;
    Median = "median", 1..=1, Raw, true;
    MedianLow = "median_low", 1..=1, Raw, true;
    MedianHigh = "median_high", 1..=1, Raw, true;
    Quantile = "quantile", 2..=2, Raw, true;
    Support = "support", 1..=1, Raw, true;
    Cdf = "cdf", 2..=2, Raw, true;
    Pmf = "pmf", 2..=2, Raw, true;
    Pdf = "pdf", 2..=2, Raw, true;
    // Probability helpers
    Prob = "prob", 1..=1, Raw, true;
    Odds = "odds", 1..=1, Lift, true;
    Logit = "logit", 1..=1, Lift, true;
    InvLogit = "inv_logit", 1..=1, Lift, true;
    // Dates
    Date = "date", 1..=3, Lift, true;
    ParseDate = "parse_date", 1..=1, Lift, true;
    DateTime = "datetime", 1..=7, Lift, true;
    ParseDateTime = "parse_datetime", 1..=1, Lift, true;
    AddDays = "add_days", 2..=2, Lift, true;
    AddHours = "add_hours", 2..=2, Lift, true;
    AddMinutes = "add_minutes", 2..=2, Lift, true;
    AddSeconds = "add_seconds", 2..=2, Lift, true;
    AddNanoseconds = "add_nanoseconds", 2..=2, Lift, true;
    Hour = "hour", 1..=1, Lift, true;
    Minute = "minute", 1..=1, Lift, true;
    Second = "second", 1..=1, Lift, true;
    Nanosecond = "nanosecond", 1..=1, Lift, true;
    RunDate = "$run_date", 0..=0, Raw, false;
    RunNow = "$run_now", 0..=0, Raw, false;
    Days = "days", 1..=1, Lift, true;
    Weeks = "weeks", 1..=1, Lift, true;
    Hours = "hours", 1..=1, Lift, true;
    Minutes = "minutes", 1..=1, Lift, true;
    Seconds = "seconds", 1..=1, Lift, true;
    Milliseconds = "milliseconds", 1..=1, Lift, true;
    Microseconds = "microseconds", 1..=1, Lift, true;
    Nanoseconds = "nanoseconds", 1..=1, Lift, true;
    ParseDuration = "parse_duration", 1..=1, Lift, true;
    AddWorkdays = "add_workdays", 2..=3, Lift, true;
    IsWorkday = "is_workday", 1..=2, Lift, true;
    AddMonths = "add_months", 2..=2, Lift, true;
    AddYears = "add_years", 2..=2, Lift, true;
    StartOfMonth = "start_of_month", 1..=1, Lift, true;
    EndOfMonth = "end_of_month", 1..=1, Lift, true;
    Year = "year", 1..=1, Lift, true;
    DayOfYear = "day_of_year", 1..=1, Lift, true;
    IsoWeek = "iso_week", 1..=1, Lift, true;
    IsoWeekYear = "iso_week_year", 1..=1, Lift, true;
    Quarter = "quarter", 1..=1, Lift, true;
    Month = "month", 1..=1, Lift, true;
    Day = "day", 1..=1, Lift, true;
    Weekday = "weekday", 1..=1, Lift, true;
    // Internal helpers used by the lowering pass
    /// The prefix `typeof` operator, which inspects its operand without lifting.
    Typeof = "$typeof", 1..=1, Raw, false;
    /// A boolean recipe for an immediately observed draw. Unlike `P`, this
    /// keeps the unresolved mass of a distribution.
    BooleanLaw = "$boolean_law", 1..=1, Raw, false;
    /// Evaluate a read-only test query; true asks for its counterexample law.
    TestQuery = "$test_query", 2..=2, Raw, false;
    /// Strict scalar likelihood for `score`; unlike `bernoulli`, never lifts.
    ScoreLaw = "$score_law", 1..=1, Raw, false;
    /// Checks a `for` loop's collection and turns it into something indexable.
    IterItems = "$iter_items", 1..=1, Raw, false;
    /// Checks a `repeat` count.
    RepeatCount = "$repeat_count", 1..=1, Raw, false;
    /// 100% if the value is certainly false, else 0% (for `and` with hoisted parts).
    IsFalse = "$is_false", 1..=1, Raw, false;
    /// 100% if the value is certainly true, else 0% (for `or` with hoisted parts).
    IsTrue = "$is_true", 1..=1, Raw, false;
    /// 100% if the value is a list of the given length (list patterns).
    IsListOfLen = "$is_list_of_len", 2..=2, Raw, false;
    /// A collection literal written where a bag is declared: a list of its
    /// items, or a map from each item to its count.
    BagLiteral = "$bag_literal", 1..=1, Raw, false;
    SetLiteral = "$set_literal", 1..=1, Raw, false;
    /// Materialize an iterable at a spread's evaluation position.
    SpreadItems = "$spread_items", 1..=1, Raw, false;
    /// Checks that a `match` subject is a settled value, not a distribution.
    Settled = "$settled", 1..=1, Raw, false;
    /// The last element of a list (for `pop`).
    Last = "$last", 1..=1, Raw, false;
    /// A list without its last element (for `pop`).
    DropLast = "$drop_last", 1..=1, Raw, false;
    /// The `env` constant: the host's environment snapshot.
    RunEnv = "$run_env", 0..=0, Raw, false;
}

impl Builtin {
    pub fn accepts_arity(self, n: usize) -> bool {
        match self {
            Self::Date => matches!(n, 1 | 3),
            Self::DateTime => matches!(n, 1 | 6 | 7),
            _ => {
                let (min, max) = self.arity();
                (min..=max).contains(&n)
            }
        }
    }

    pub fn accepts_spread(self) -> bool {
        matches!(
            self,
            Builtin::List | Builtin::Set | Builtin::Bag | Builtin::Min | Builtin::Max
        )
    }

    pub fn is_collection_constructor(self) -> bool {
        matches!(self, Builtin::List | Builtin::Set | Builtin::Bag)
    }

    /// Arguments whose declared domain is `prob`, including method receivers.
    pub fn probability_parameter(self, index: usize) -> bool {
        matches!(
            (self, index),
            (Self::Bernoulli | Self::Geometric | Self::Odds | Self::Logit, 0)
                | (Self::Binomial | Self::Quantile, 1)
                | (Self::Estimate | Self::NormalEstimate, 2)
        )
    }
    pub fn from_name(name: &str) -> Option<Builtin> {
        Builtin::ALL.iter().copied().find(|b| b.is_public() && b.name() == name)
    }

    /// Methods that change the collection they're called on.
    pub fn is_mutating(self) -> bool {
        matches!(self, Builtin::Push | Builtin::Insert | Builtin::Remove | Builtin::Pop)
    }

    /// Built-ins that can call a function they're given, like `map`.
    pub fn calls_functions(self) -> bool {
        use Builtin as B;
        matches!(
            self,
            B::Map
                | B::Filter
                | B::Reduce
                | B::Count
                | B::Any
                | B::Minimum
                | B::Maximum
                | B::Sort
                | B::SortDesc
                | B::Highest
                | B::Lowest
        )
    }
}

/// A named value. A program's own variables, variants and functions hide
/// it, so `let e = 5` still works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Constant {
    Pi,
    E,
    EulerGamma,
    Today,
    Now,
    Env,
}

impl Constant {
    pub const ALL: &'static [Constant] = &[
        Constant::Pi,
        Constant::E,
        Constant::EulerGamma,
        Constant::Today,
        Constant::Now,
        Constant::Env,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Constant::Pi => "pi",
            Constant::E => "e",
            Constant::EulerGamma => "euler_gamma",
            Constant::Today => "today",
            Constant::Now => "now",
            Constant::Env => "env",
        }
    }

    /// Static numeric values; `today`, `now` and `env` are supplied by the
    /// execution context.
    pub fn value(self) -> Option<f64> {
        Some(match self {
            Constant::Pi => std::f64::consts::PI,
            Constant::E => std::f64::consts::E,
            Constant::EulerGamma => std::f64::consts::EULER_GAMMA,
            Constant::Today | Constant::Now | Constant::Env => return None,
        })
    }

    pub fn from_name(name: &str) -> Option<Constant> {
        Constant::ALL.iter().copied().find(|c| c.name() == name)
    }
}
