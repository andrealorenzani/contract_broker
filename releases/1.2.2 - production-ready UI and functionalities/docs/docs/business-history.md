# Business: audit history (0.3.0)

The broker keeps a history of the outages declared by the teams and of the contracts that were found broken, so that a team can see later what was reported, when, and by whom.

## Requirements

- REQ-069 (implemented): The broker keeps an audit history of declared outages: every outage declaration (REQ-065) and every faulty state set or cleared on the map, by API or by MCP. Each entry records the service, the team and account that made the change, the time, and for an outage the severity and the affected components returned. The history survives a restart and cannot be edited or deleted in the interface. It is shown to signed-in readers on the page (REQ-007) and returned by the REST API (REQ-006).
- REQ-070 (implemented): The broker keeps a history of broken contracts: every verification run that failed (REQ-026), with the service, version, environment, consumer, provider, time and findings. The history survives a restart and is shown on the page (REQ-007) and returned by the REST API (REQ-006).
- REQ-190 (implemented): When the retention switch of REQ-189 is on, the broker deletes every audit history entry older than the audit months set on the configuration page, pre-filled with 6 months and with no exception: the outage entries and the broken-contract entries of REQ-069 and REQ-070, the version changes of REQ-159, and every other entry. The broken-contract entries are the failed verification runs, so a failed run older than the audit months is deleted too (REQ-189). The switch and the months are separate from the run limits of REQ-189. Entries are still never deleted by hand in the interface (REQ-069). Accepted when, with the switch on and the months set, an entry older than them is gone and a newer one remains, a failed run older than them is gone too, and with the switch off every entry remains.

## Decisions

- The history keeps what was declared, not what was detected: the broker still never detects an outage by itself.
- Histories are kept without a time limit until the retention of REQ-189 is switched on by an administrator (off by default, REQ-190); no other deletion is offered. From 0.4.0 the histories are kept when a team is removed or a service is reassigned (assumption, REQ-081, REQ-082); each entry keeps the team and service names as recorded.

## Known limitations

- The history shows the declarations as made; a declaration that a team did not make correctly stays in the history.
