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

/// A significant result's p, as a long shot that landed.
pub fn luck(p: f64) -> String {
    format!(
        "A nobody knocking down the champion? By luck alone, a punch like that would land {}.",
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

/// Adjusted R².
pub fn charge() -> String {
    "Mickey only counts the training that pulls its weight. Exercises that add nothing get marked down.".into()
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
    "How far Mickey's calls miss the real fights. Smaller is closer, and it only means something next to another call.".into()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luck_reads_as_one_time_in_n() {
        assert_eq!(one_in(0.0409), "about 1 time in 24");
        assert_eq!(one_in(0.000001), "less than 1 time in 100,000");
        assert!(luck(0.0409).ends_with("would land about 1 time in 24."));
    }

    #[test]
    fn a_slope_names_its_size_and_holds_the_rest() {
        let t = slope("3.9", true, true);
        assert!(t.contains("about 3.9 fewer punches"), "{t}");
        assert!(t.contains("however hard he works the sides of beef"));
        assert!(slope("2", false, false).contains("about 2 more punches"));
    }
}
