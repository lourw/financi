The Load starter rules confirm form showed only a one-line plan summary,
and its "Create missing categories" checkbox sat off-centre from the
Cancel and Load buttons.

Add a muted help line (cat:starter-help) explaining that existing rules
are kept and existing patterns skipped, plus a muted line
(cat:starter-new-categories) listing up to 6 of the categories the plan
would create (Parent > Child, "and N more") while the checkbox is on.
Move the checkbox and buttons onto one items_center controls row so all
three share a vertical centre; the_starter_form_explains_and_aligns
regression-tests the lines and the 1 px alignment. Updates the
ui-conventions Categories section.
