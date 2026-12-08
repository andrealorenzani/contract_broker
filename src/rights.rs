// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

//! What each role may do: the only place where roles get rights. Pure, no I/O.
//!
//! Seeing and changing one's own account needs no right: every signed-in account may.

use crate::model::Role;

/// Something a role may be allowed to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Right {
    /// View the broker data on the web page.
    ViewData,
    /// Manage teams and write tokens.
    ManageTeams,
    /// Remove a team, with its services.
    RemoveTeams,
    /// Give a service to another team.
    AssignServices,
    /// Manage users and roles, and reset passwords.
    ManageUsers,
    /// View and change the settings.
    ViewSettings,
    /// Mark services as faulty and clear the mark.
    MarkFaults,
    /// Import API files in the browser, for any service: accounts belong to no team.
    ImportDefinitions,
}

/// Whether the role has the right.
pub fn allows(role: Role, right: Right) -> bool {
    match role {
        Role::Untrusted => false,
        Role::Reader => matches!(right, Right::ViewData),
        Role::Writer => matches!(
            right,
            Right::ViewData
                | Right::ManageTeams
                | Right::RemoveTeams
                | Right::MarkFaults
                | Right::ImportDefinitions
        ),
        Role::Admin => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // covers: REQ-036, REQ-040, REQ-056, REQ-081, REQ-082, REQ-193
    #[test]
    fn the_full_matrix_of_roles_and_rights() {
        let rights = [
            Right::ViewData,
            Right::ManageTeams,
            Right::ManageUsers,
            Right::ViewSettings,
            Right::MarkFaults,
            Right::RemoveTeams,
            Right::AssignServices,
            Right::ImportDefinitions,
        ];
        let expected = [
            (Role::Untrusted, [false; 8]),
            (
                Role::Reader,
                [true, false, false, false, false, false, false, false],
            ),
            (
                Role::Writer,
                [true, true, false, false, true, true, false, true],
            ),
            (Role::Admin, [true; 8]),
        ];
        for (role, row) in expected {
            for (right, allowed) in rights.into_iter().zip(row) {
                assert_eq!(allows(role, right), allowed, "{role} {right:?}");
            }
        }
    }
}
