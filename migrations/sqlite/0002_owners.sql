-- SPDX-License-Identifier: GPL-3.0-only

-- A service belongs to one team instead of being granted to teams. A service with several
-- former grants goes to the team with the lowest id; one without a grant stays unowned.
ALTER TABLE services ADD COLUMN team_id INTEGER REFERENCES teams (id);

UPDATE services SET team_id =
    (SELECT MIN(g.team_id) FROM team_services g WHERE g.service = services.name);

CREATE INDEX services_team ON services (team_id);

DROP TABLE team_services;
