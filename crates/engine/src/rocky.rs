//! "Let's ask Rocky" (the owner, 2026-12-10): each result card has a
//! box of its own that puts the card's numbers into a scene from Rocky
//! (1976), so a student sees the same number at work somewhere familiar and
//! goes to watch the film. Each line is a fixed sentence about the film's
//! story filled in with the user's numbers: a made-up situation, never a
//! quote from the film and never a claim about the user's own data.

/// The box's title.
pub const TITLE: &str = "Let's ask Rocky";
/// The line under each scene.
pub const FOOTER: &str = "From Rocky (1976). Watch for it.";

/// How often luck alone would give it: "about 1 time in 24", or "less than
/// 1 time in 100,000".
pub fn one_in(p: f64) -> String {
    if p < 0.00001 {
        "less than 1 time in 100,000".into()
    } else {
        let n = (1.0 / p).round().max(1.0);
        format!("about 1 time in {}", crate::explain::whole(n))
    }
}

/// A predictor that raises the odds: `how` is "4% higher odds" or
/// "6.1 times the odds".
pub fn odds_up(how: &str) -> String {
    format!(
        "Each extra morning run up the art museum steps gives Rocky {how} of going the distance with Apollo Creed."
    )
}

/// A predictor that lowers the odds: `how` is "13% lower odds" or "0.25
/// times the odds".
pub fn odds_down(how: &str) -> String {
    format!(
        "Each extra night out with Paulie gives Rocky {how} of going the distance with Apollo Creed."
    )
}

/// A significant result's p: how often a run of results like this would
/// come along if the thing made no difference.
pub fn luck(p: f64) -> String {
    format!(
        "If Rocky's training made no difference at all, a run of results like his would still come along {}.",
        one_in(p)
    )
}

/// A slope in a linear model: `amount` is the coefficient's size, `held`
/// whether other predictors are held the same.
pub fn slope(amount: &str, down: bool, held: bool) -> String {
    let held = if held {
        ", however hard he works the sides of beef in the meat locker"
    } else {
        ""
    };
    if down {
        format!(
            "Every extra hour Rocky spends collecting debts for the loan shark means about {amount} fewer punches landed in sparring that week{held}."
        )
    } else {
        format!(
            "Every extra morning of roadwork means about {amount} more punches Rocky lands in sparring that week{held}."
        )
    }
}

/// A result that is not significant.
pub fn no_link() -> String {
    "Feeding his turtles, Cuff and Link, shows no clear link with how Rocky does in the ring. It might help a little or not at all: the evidence can't tell.".into()
}

/// The intercept.
pub fn start() -> String {
    "Rocky with no training at all is the starting point: a club fighter who has just lost his locker at the gym. Nobody bets on that Rocky. It only sets where the line begins.".into()
}

/// R² (or McFadden's): `share` explained, `rest` left over.
pub fn share(share: &str, rest: &str) -> String {
    format!(
        "Roadwork and the meat locker account for {share} of Rocky's improvement. The other {rest} is raw eggs, Adrian and the Philadelphia winter."
    )
}

/// Adjusted R²: `share` of the differences, once every predictor that adds
/// nothing is docked.
pub fn charge(share: &str) -> String {
    format!("Once Mickey docks every exercise that adds nothing, the training plan still accounts for {share} of Rocky's improvement.")
}

/// The typical miss of a linear model.
pub fn miss(amount: &str) -> String {
    format!(
        "Mickey can call how Rocky's sparring will go, but he's typically off by about {amount}."
    )
}

/// The test of the whole model (F, or the likelihood-ratio test).
pub fn whole_plan(beats: bool) -> String {
    if beats {
        "Mickey's whole training plan makes a real difference, far more than luck would.".into()
    } else {
        "Mickey's whole training plan does no better than luck. Back to the drawing board.".into()
    }
}

/// AIC (and BIC).
pub fn simplest() -> String {
    "Mickey wants the simplest plan that works. Every extra exercise has to earn its place, or it's out.".into()
}

/// The deviance of a logistic model.
pub fn misfit() -> String {
    "Mickey scores how far his calls miss the real fights. The score means little alone; next to another plan's score, the smaller one wins.".into()
}

/// McFadden's R²: `share` of the guesswork cut, `excellent` from 0.2.
pub fn guesswork(share: &str, excellent: bool) -> String {
    if excellent {
        format!(
            "Nobody saw Rocky coming: predicting a fight is hard. A call that cuts the guesswork by {share} is excellent."
        )
    } else {
        format!(
            "Nobody saw Rocky coming: predicting a fight is hard. A call that cuts the guesswork by {share} still helps, but only a little."
        )
    }
}

/// The rows a model used.
pub fn sessions(n: &str) -> String {
    format!("Mickey judges Rocky on {n} sparring sessions. The ones he skipped don't count.")
}

/// The spread check: `look` when the spread changes.
pub fn spread(look: bool) -> String {
    if look {
        "Rocky's punches land tight and steady in the early rounds and scatter wildly in the late ones. One average for the whole fight would hide how shaky the late rounds are.".into()
    } else {
        "Rocky's punches land just as steadily in round 15 as in round 1.".into()
    }
}

/// The normal-residuals check: `look` when the misses are not bell-shaped.
pub fn bell(look: bool) -> String {
    if look {
        "Most of Rocky's misses are near misses, but a few are wild haymakers, more than the usual bell shape allows.".into()
    } else {
        "Most of Rocky's misses are near misses and only a few go wide: the usual bell shape."
            .into()
    }
}

/// The straight-line check (RESET, or Box–Tidwell): `look` when it bends.
pub fn bend(look: bool) -> String {
    if look {
        "The first weeks of roadwork add a lot to Rocky's stamina, the later weeks less and less: a curve, not a straight line.".into()
    } else {
        "Every week of roadwork adds about the same to Rocky's stamina, week 1 or week 10: a straight line.".into()
    }
}

/// The tangle check (VIF): `fine` when the predictors can be told apart.
pub fn tangle(fine: bool) -> String {
    if fine {
        "Rocky does his roadwork and his sparring on different days, so Mickey can tell which one helps.".into()
    } else {
        "Rocky always runs the museum steps right after his roadwork, so nobody can say which one built his legs.".into()
    }
}

/// The cases-that-pull check: `some` when a case pulls hard.
pub fn pull(some: bool) -> String {
    if some {
        "One fight, against the world champion, pulls Rocky's record more than all his club bouts put together.".into()
    } else {
        "No single fight pulls Rocky's record much: each club bout counts about the same.".into()
    }
}

/// A predictor in a Poisson model: `times` is the rate ratio, "1.5" or
/// "0.5".
pub fn count_slope(times: &str, down: bool) -> String {
    if down {
        format!("Each extra night out with Paulie means {times} times the punches Rocky lands in a round.")
    } else {
        format!("Each extra morning run up the art museum steps means {times} times the punches Rocky lands in a round.")
    }
}

/// The intercept of a Poisson model.
pub fn count_start() -> String {
    "Rocky with no training at all is the starting point: a club fighter who lands only a handful of punches a round. Nobody bets on that Rocky. It only sets where the count begins.".into()
}

/// The spread of the counts: `more` when they vary more than a Poisson
/// model expects, `less` when they vary less.
pub fn count_spread(more: bool, less: bool) -> String {
    if more {
        "In some rounds Rocky lands a flurry and in others barely a punch: more up and down than a steady count would give.".into()
    } else if less {
        "Rocky lands nearly the same number of punches every round, steadier than luck alone would give.".into()
    } else {
        "Rocky's punches per round go up and down about as much as a steady fighter's would: no more, no less.".into()
    }
}

/// A negative binomial model's theta: `extra` when the counts spread beyond
/// Poisson clearly.
pub fn extra_spread(extra: bool) -> String {
    if extra {
        "Rocky's rounds swing more than a steady count would, and the data show it plainly: that swing is what theta measures, and a plain Poisson count would miss it.".into()
    } else {
        "Rocky's rounds go up and down about as much as a steady count's would: the data do not show a clear swing, so theta has little to measure.".into()
    }
}

/// The fit of the counts: `look` when the model misses them.
pub fn count_fit(look: bool) -> String {
    if look {
        "Mickey's call of how many punches Rocky lands each round misses the real fights by more than luck explains: something about how Rocky trains isn't in the plan.".into()
    } else {
        "Mickey's call of how many punches Rocky lands each round comes out about where the real fights do.".into()
    }
}

/// Zeros: `more`, `fewer` or neither than the model expects.
pub fn count_zeros(more: bool, fewer: bool) -> String {
    if more {
        "Far more rounds end with Rocky landing nothing at all than a steady count would give: some rounds he never gets going.".into()
    } else if fewer {
        "Rocky lands at least one punch in every round, though a steady count would give a few blank ones.".into()
    } else {
        "The rounds where Rocky lands nothing are about as many as a steady count would give."
            .into()
    }
}

/// The offset: counts per unit of exposure.
pub fn exposure(unit: &str) -> String {
    format!("Mickey counts Rocky's punches per {unit}, not per fight, so a 15-round fight and a 4-round bout compare fairly. That is the offset.")
}

/// The separation check: `look` when rows are predicted perfectly.
pub fn separation(look: bool) -> String {
    if look {
        "If Rocky won every fight he trained for and lost every one he didn't, nobody could say how much training helps: there's no loss to compare with.".into()
    } else {
        "Rocky sometimes wins without training and sometimes loses with it, so the odds can be measured.".into()
    }
}

/// The events-per-predictor check: `rare` wins (or losses) for `k` things
/// at once.
pub fn events(rare: &str, k: &str, look: bool) -> String {
    if look {
        format!("Judging Rocky's chances from {rare} wins while weighing {k} things at once is guesswork.")
    } else {
        format!("With {rare} wins to go on, Mickey can weigh {k} things at once.")
    }
}

// ---- the Visualizations shelf (batch 3) ----

/// The coefficient plot on one scale: the predictor that matters most
/// (`down` when it lowers the outcome) and, when there is one, how many
/// `times` as much as the next (`next_down` when that one lowers it).
pub fn ruler(down: bool, next: Option<(&str, bool)>) -> String {
    let top = if down {
        "nights out with Paulie matter most"
    } else {
        "morning roadwork matters most"
    };
    let start = format!("Mickey sizes up all of Rocky's habits with one ruler: {top}");
    match next {
        None => format!("{start}."),
        Some((times, next_down)) => {
            let other = match (down, next_down) {
                (true, true) => "his hours collecting debts for the loan shark",
                (true, false) => "his roadwork",
                (false, true) => "his nights out with Paulie",
                (false, false) => "his one-armed push-ups",
            };
            if times == "1" {
                format!("{start}, about as much as {other}.")
            } else {
                format!("{start}, about {times} times as much as {other}.")
            }
        }
    }
}

/// The predicted line of a linear model, from `from` to `to`.
pub fn slide(from: &str, to: &str, down: bool) -> String {
    if down {
        format!("As Rocky piles on hours collecting debts for the loan shark, Mickey's book has his sparring score sliding from {from} to {to}.")
    } else {
        format!("As Rocky piles on mornings of roadwork, Mickey's book has his sparring score climbing from {from} to {to}.")
    }
}

/// The residuals' picture: `marked` sessions far from the rest.
pub fn cloud(marked: usize) -> String {
    let far = match marked {
        0 => String::new(),
        1 => " One session lands far from the rest, and Mickey looks at it first.".into(),
        n => format!(
            " {} sessions land far from the rest, and Mickey looks at those first.",
            crate::explain::whole(n as f64)
        ),
    };
    format!("After every sparring session, Mickey jots down how far Rocky's score landed from his call. Misses scattered evenly above and below mean his calls are sound; misses that fan out or curve mean he's missing something.{far}")
}

/// A linear prediction: the call, the range of the average and of one
/// session.
pub fn call(fit: &str, avg: (&str, &str), one: (&str, &str)) -> String {
    format!(
        "Mickey calls Rocky's next sparring score at about {fit}. Over many sessions like it, the average should land between {} and {}, but any one session could go anywhere from {} to {}.",
        avg.0, avg.1, one.0, one.1
    )
}

/// The chance along a predictor, from `from` to `to`.
pub fn chance_slide(from: &str, to: &str, down: bool) -> String {
    if down {
        format!("As Rocky's nights out with Paulie pile up, his chance of going the distance with Apollo Creed slides from {from} to {to}.")
    } else {
        format!("As Rocky's mornings of roadwork pile up, his chance of going the distance with Apollo Creed climbs from {from} to {to}.")
    }
}

/// The chance at three levels of a second predictor, the first held the
/// same: `chances` in the levels' order.
pub fn chance_levels(chances: &str, down: bool) -> String {
    if down {
        format!("Same roadwork every morning, but more nights out with Paulie: Rocky's chance of going the distance slides from {chances}.")
    } else {
        format!("Same roadwork every morning, but more rounds in the ring with Mickey: Rocky's chance of going the distance climbs from {chances}.")
    }
}

/// A logistic prediction: `pct` chance, `of_100` of every 100.
pub fn tonight(pct: &str, of_100: &str) -> String {
    format!("Mickey gives Rocky a {pct} chance of going the distance tonight: in {of_100} fights like this one, he would. But tonight there's only one fight.")
}

// ---- the Poisson shelf (batch 4) ----

/// The expected count along a predictor, from `from` to `to`.
pub fn count_slide(from: &str, to: &str, down: bool) -> String {
    if down {
        format!("As Rocky's nights out with Paulie pile up, the punches he lands in a round slide from {from} to {to}.")
    } else {
        format!("As Rocky's mornings of roadwork pile up, the punches he lands in a round climb from {from} to {to}.")
    }
}

/// The expected count at three levels of a second predictor, the first held
/// the same: `counts` in the levels' order.
pub fn count_levels(counts: &str, down: bool) -> String {
    if down {
        format!("Same roadwork every morning, but more nights out with Paulie: the punches Rocky lands in a round slide from {counts}.")
    } else {
        format!("Same roadwork every morning, but more rounds in the ring with Mickey: the punches Rocky lands in a round climb from {counts}.")
    }
}

/// A Poisson prediction: `mu` punches in a round like this one, and when
/// there is one the `range` a single round could bring.
pub fn count_tonight(mu: &str, range: Option<&str>) -> String {
    match range {
        Some(r) => format!("Mickey figures Rocky lands about {mu} punches in a round like this one. Any single round could bring anywhere from {r}."),
        None => format!("Mickey figures Rocky lands about {mu} punches in a round like this one."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shelf_scenes_carry_the_numbers() {
        assert_eq!(
            ruler(true, Some(("1.5", false))),
            "Mickey sizes up all of Rocky's habits with one ruler: nights out with Paulie matter most, about 1.5 times as much as his roadwork."
        );
        assert!(ruler(false, None).ends_with("morning roadwork matters most."));
        assert!(slide("27.0", "14.4", true).contains("from 27.0 to 14.4"));
        assert!(odds_down("55% lower odds").contains("gives Rocky 55% lower odds of going"));
        assert!(separation(true).ends_with("there's no loss to compare with."));
        assert!(charge("82%").contains("still accounts for 82% of Rocky's improvement"));
        assert!(cloud(2).contains("2 sessions land far"));
        assert!(!cloud(0).contains("far from the rest"));
    }

    #[test]
    fn luck_reads_as_one_time_in_n() {
        assert_eq!(one_in(0.0409), "about 1 time in 24");
        assert_eq!(one_in(0.000001), "less than 1 time in 100,000");
        assert_eq!(
            luck(0.0409),
            "If Rocky's training made no difference at all, a run of results like his would still come along about 1 time in 24."
        );
    }

    #[test]
    fn a_slope_names_its_size_and_holds_the_rest() {
        let t = slope("3.9", true, true);
        assert!(t.contains("about 3.9 fewer punches"), "{t}");
        assert!(t.contains("however hard he works the sides of beef"));
        assert!(slope("2", false, false).contains("about 2 more punches"));
    }

    #[test]
    fn the_count_scenes_carry_the_numbers() {
        assert!(count_slide("1.2", "4.8", false).contains("climb from 1.2 to 4.8"));
        assert!(count_levels("2 to 3 to 5", true).contains("slide from 2 to 3 to 5"));
        assert!(count_tonight("2.65", Some("0 to 6")).contains("anywhere from 0 to 6"));
        assert!(!count_tonight("2.65", None).contains("anywhere"));
    }
}
