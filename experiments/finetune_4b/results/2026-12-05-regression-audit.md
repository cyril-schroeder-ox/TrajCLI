# Fresh-test regression audit

These 11 cases were correct for the preceding adapter and incorrect for the selected new adapter. They are a subset of the new adapter's 55 failures. This audit records observed plans; proposed remedies below have not been implemented or claimed as fixes. The test is now known regression data for any subsequent changes.

## v3-test-001-00: Hex copying

**Request:** Can you make these changes: chain M should be #9B9F96; do not conceal or reveal any other chains please.

**Observed:** Changed #9B9F96 to #9B9B96.

**Expected plan:** `["entity chain M #9B9F96"]`

**Actual commands:** `["entity chain M #9B9B96"]`

**Proposed remedy:** Check literal colour values and retry a mismatched proposal.

## v3-test-002-01: Loaded membership

**Request:** Can you make these changes: I want just chain H visible, with no atoms unloaded.

**Observed:** Unloaded the other chain despite the explicit no-unloading constraint.

**Expected plan:** `["hide all", "show 'chainID H'"]`

**Actual commands:** `["hide all", "show 'chainID H'", "remove all", "add 'chainID H'"]`

**Proposed remedy:** Block membership changes under an explicit preservation constraint; train visibility/load contrast examples.

## v3-test-002-02: Loaded membership

**Request:** Can you make these changes: I want just chain O visible, with no atoms unloaded.

**Observed:** Unloaded the other chain despite the explicit no-unloading constraint.

**Expected plan:** `["hide all", "show 'chainID O'"]`

**Actual commands:** `["hide all", "show 'chainID O'", "remove all", "add 'chainID O'"]`

**Proposed remedy:** Same preservation guard and contrastive examples.

## v3-test-002-08: Loaded membership

**Request:** Can you make these changes: I want just chain O visible, with no atoms unloaded. Leave unrelated settings unchanged.

**Observed:** Removed all loaded atoms and left an empty view.

**Expected plan:** `["hide all", "show 'chainID O'"]`

**Actual commands:** `["hide all", "show 'chainID O'", "remove all"]`

**Proposed remedy:** Same preservation guard; include existing layers and hidden-chain states.

## v3-test-008-02: Visibility scope

**Request:** Can you make these changes: leave chain P alone on screen, but retain all other loaded atoms; put trajectory looping off for me please.

**Observed:** Hid the chain that should have remained visible.

**Expected plan:** `["hide all", "show 'chainID P'", "loop off"]`

**Actual commands:** `["hide 'chainID P'", "loop off"]`

**Proposed remedy:** Train paired show-only/hide examples; verify the targeted visible atom set.

## v3-test-014-08: Visibility scope

**Request:** In this scene, leave chain V alone on screen, but retain all other loaded atoms. Then the default colour for ions should be #69AD80. Then base the molecular colouring on charge. Leave unrelated settings unchanged.

**Observed:** Hid and re-showed the target but left the other chain visible.

**Expected plan:** `["hide all", "show 'chainID V'", "entity ion '*' #69AD80", "color charge"]`

**Actual commands:** `["hide 'chainID V'", "show 'chainID V'", "entity ion '*' #69AD80", "color charge"]`

**Proposed remedy:** Same scope examples and target-effect checks.

## v3-test-018-00: Dropped clause

**Request:** Can you make these changes: put interface text off for me; give me #800080 Glossy ions around chain M, limited to 0.66 nm, without restyling protein; change the trajectory speed value to 6; change simulation-cell outline to off. Leave unrelated settings unchanged.

**Observed:** Applied Glossy but omitted the requested purple ion colour.

**Expected plan:** `["text off", "ions 6.6 'chainID M'", "material apply ions Glossy", "entity ion '*' #800080", "speed 6", "box off"]`

**Actual commands:** `["text off", "ions 6.6 'chainID M'", "material apply ions Glossy", "speed 6", "box off"]`

**Proposed remedy:** Train compact multi-attribute requests and check action completeness.

## v3-test-022-03: Invalid command and dropped action

**Request:** In this scene, change interface text to on. Then change simulation-cell outline to on. Then assign the charge molecular palette. Then from this frame, skip 1 frames forward. Leave unrelated settings unchanged.

**Observed:** Proposed palette charge and omitted the requested frame advance.

**Expected plan:** `["text on", "box on", "color charge", "frame 5"]`

**Actual commands:** `["text on", "box on", "palette charge"]`

**Proposed remedy:** Reject invalid commands and request a corrected complete plan. Fixing the command alone does not restore the missing action.

## v3-test-025-07: Invalid command

**Request:** In this scene, keep the base molecule and add #E5974B spheres for chain K residue 7; assign the hydrophobicity molecular palette; the base molecule should use wireframe geometry; just recolour chain J #FFC0CB, leaving the displayed chains alone; change zoom by a factor of 1.8.

**Observed:** Used palette hydrophobicity instead of color hydrophobicity.

**Expected plan:** `["layer add site spheres 'chainID K and resid 7'", "layer color site #E5974B", "color hydrophobicity", "style wireframe", "entity chain J #FFC0CB", "zoom 1.8"]`

**Actual commands:** `["layer add site spheres 'chainID K and resid 7'", "layer color site #E5974B", "palette hydrophobicity", "style wireframe", "entity chain J #FFC0CB", "zoom 1.8"]`

**Proposed remedy:** Use typed/validated colour-scheme actions and deterministic compilation.

## v3-test-026-05: Colour/material confusion

**Request:** In this scene, scale the current magnification 2.25 times. Then put trajectory looping on for me. Then recolour the ion spheres magenta, keeping protein colours. Then put interface text off for me. Then I want just chain C visible, with no atoms unloaded.

**Observed:** Treated Magenta as an ion material rather than a colour.

**Expected plan:** `["zoom 2.25", "loop on", "entity ion '*' #FF00FF", "text off", "hide all", "show 'chainID C'"]`

**Actual commands:** `["zoom 2.25", "loop on", "material apply ions Magenta", "text off", "hide all", "show 'chainID C'"]`

**Proposed remedy:** Validate material choices and separate colour/material fields in plans and training.

## v3-test-032-01: Unrequested invalid action

**Request:** Can you make these changes: the default colour for ions should be #800080. Then I want just chain R visible, with no atoms unloaded. Then change simulation-cell outline to on. Then set the movie direction reverse. Then choose snapshot 16 using one-based frame numbers. Then can the projection be perspective.

**Observed:** Added load-stride 0 to a request that did not ask to change loading.

**Expected plan:** `["entity ion '*' #800080", "hide all", "show 'chainID R'", "box on", "direction reverse", "frame 15", "projection perspective"]`

**Actual commands:** `["entity ion '*' #800080", "hide all", "show 'chainID R'", "load-stride 0", "box on", "direction reverse", "frame 15", "projection perspective"]`

**Proposed remedy:** Validate positive numeric ranges and reject unrelated loading changes.
