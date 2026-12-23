import Foundation
@testable import Noura
import UIKit

struct DemoState: Codable {
    var workspaces: [WorkspaceSummary]
    var currentWorkspaceID: String
    var profile: UserProfile
    var states: [String: WorkspaceState]
}

struct WorkspaceState: Codable {
    var files: [FileNode]
    var notes: [NoteDocument]
    var tasks: [TaskItem]
    var projects: [ProjectItem]
    var events: [CalendarEvent]
    var threads: [ChatThread]
    var messages: [String: [ChatMessage]]
    var attachments: [String: Data]

    static let empty = WorkspaceState(
        files: [], notes: [], tasks: [], projects: [], events: [],
        threads: [], messages: [:], attachments: [:]
    )
}

enum DemoSeed {
    static let storageKey = "noura.demo.state.v1"

    static func make(now: Date = Date()) -> DemoState {
        let calendar = Calendar.current
        let today = calendar.startOfDay(for: now)

        func day(_ offset: Int, _ hour: Int = 9, _ minute: Int = 0) -> Date {
            let base = calendar.date(byAdding: .day, value: offset, to: today) ?? today
            return calendar.date(bySettingHour: hour, minute: minute, second: 0, of: base) ?? base
        }
        func ago(minutes: Int = 0, hours: Int = 0, days: Int = 0) -> Date {
            now.addingTimeInterval(-Double(minutes * 60 + hours * 3600 + days * 86400))
        }

        let demo = demoWorkspace(today: today, now: now, day: day, ago: ago)
        let field = fieldNotesWorkspace(today: today, now: now, day: day, ago: ago)

        return DemoState(
            workspaces: [
                WorkspaceSummary(id: "ws-demo", name: "Noura Démo", detail: "On this iPhone", kind: .local),
                WorkspaceSummary(id: "ws-field", name: "Field Notes", detail: "On this iPhone", kind: .local)
            ],
            currentWorkspaceID: "ws-demo",
            profile: UserProfile(displayName: "Raphaël"),
            states: ["ws-demo": demo, "ws-field": field]
        )
    }

    // MARK: - Noura Démo

    private static func demoWorkspace(
        today: Date,
        now: Date,
        day: (Int, Int, Int) -> Date,
        ago: (Int, Int, Int) -> Date
    ) -> WorkspaceState {
        let folderJournal = "fld-journal"
        let folderProjects = "fld-projects"
        let folderReference = "fld-reference"
        let folderMeetings = "fld-meetings"
        let folderPersonal = "fld-personal"
        let folderAttachments = "fld-attachments"
        let folderArchive = "fld-archive"

        let files: [FileNode] = [
            FileNode(id: folderJournal, parentID: nil, title: "Journal", kind: .folder, modifiedAt: ago(0, 4, 0), byteSize: nil),
            FileNode(id: folderProjects, parentID: nil, title: "Projects", kind: .folder, modifiedAt: ago(0, 26, 0), byteSize: nil),
            FileNode(id: folderReference, parentID: nil, title: "Reference", kind: .folder, modifiedAt: ago(0, 0, 4), byteSize: nil),
            FileNode(id: folderMeetings, parentID: nil, title: "Meetings", kind: .folder, modifiedAt: ago(0, 2, 0), byteSize: nil),
            FileNode(id: folderPersonal, parentID: nil, title: "Personal", kind: .folder, modifiedAt: ago(0, 0, 6), byteSize: nil),
            FileNode(id: folderAttachments, parentID: nil, title: "Attachments", kind: .folder, modifiedAt: ago(0, 0, 3), byteSize: nil),
            FileNode(id: folderArchive, parentID: nil, title: "Archive", kind: .folder, modifiedAt: ago(0, 0, 30), byteSize: nil),

            FileNode(id: "f-welcome", parentID: nil, title: "Welcome to Noura", kind: .note, modifiedAt: ago(18, 0, 0), byteSize: nil),

            FileNode(id: "f-today", parentID: folderJournal, title: "Today", kind: .note, modifiedAt: ago(45, 0, 0), byteSize: nil),
            FileNode(id: "f-weekly", parentID: folderJournal, title: "Weekly review", kind: .note, modifiedAt: ago(0, 4, 0), byteSize: nil),

            FileNode(id: "f-roadmap", parentID: folderProjects, title: "Product roadmap", kind: .note, modifiedAt: ago(0, 0, 1), byteSize: nil),
            FileNode(id: "f-launch", parentID: folderProjects, title: "Launch checklist", kind: .note, modifiedAt: ago(0, 0, 2), byteSize: nil),
            FileNode(id: "f-offsite", parentID: folderProjects, title: "Offsite planning", kind: .note, modifiedAt: ago(0, 0, 3), byteSize: nil),

            FileNode(id: "f-reading", parentID: folderReference, title: "Reading list", kind: .note, modifiedAt: ago(0, 0, 4), byteSize: nil),
            FileNode(id: "f-fluid", parentID: folderReference, title: "Designing fluid interfaces", kind: .note, modifiedAt: ago(0, 0, 5), byteSize: nil),

            FileNode(id: "f-design-sync", parentID: folderMeetings, title: "Meeting notes — Design sync", kind: .note, modifiedAt: ago(2, 0, 0), byteSize: nil),

            FileNode(id: "f-trip", parentID: folderPersonal, title: "Trip packing list", kind: .note, modifiedAt: ago(0, 0, 6), byteSize: nil)
        ]

        let notes: [NoteDocument] = [
            NoteDocument(
                id: "f-welcome", title: "Welcome to Noura",
                body: """
                Noura keeps your notes, tasks, and projects as ordinary Markdown files in a folder you own.

                ## Start here
                - Read [[Weekly review]] to plan the week.
                - Check [[Product roadmap]] for what comes next.
                - Open Search, or type `[[` in a note to link another one.

                This workspace is a demo. Changes you make stay on this device.
                """,
                createdAt: ago(0, 0, 7), modifiedAt: ago(18, 0, 0), tags: ["start"]
            ),
            NoteDocument(
                id: "f-today", title: "Today",
                body: """
                ## Plan
                - 10:00 Design sync ([[Meeting notes — Design sync]])
                - 11:00 Focus block: [[Product roadmap]]
                - 16:30 [[Weekly review]]

                ## Capture
                - Ask Maya about the café for Friday lunch
                - Add a pricing note after the next call
                """,
                createdAt: ago(0, 8, 0), modifiedAt: ago(45, 0, 0), tags: ["daily"]
            ),
            NoteDocument(
                id: "f-weekly", title: "Weekly review",
                body: """
                A quiet hour to close the week and pick three priorities for the next one.

                ## Wins
                - Design sync landed on a simpler onboarding flow.
                - Roadmap draft is ready for comments.

                ## Next week
                - [ ] Finish [[Product roadmap]]
                - [ ] Book the offsite venue for [[Offsite planning]]
                - [ ] Share [[Meeting notes — Design sync]] with the team

                ## Inbox
                - [ ] Decide on the pricing follow-up
                """,
                createdAt: ago(0, 0, 7), modifiedAt: ago(0, 4, 0), tags: ["review"]
            ),
            NoteDocument(
                id: "f-roadmap", title: "Product roadmap",
                body: """
                ## Now
                - Simplify onboarding to three screens
                - Publish the new pricing page

                ## Next
                - Offline attachments for mobile
                - Calendar week view

                ## Later
                - Shared spaces

                Related: [[Launch checklist]] and [[Offsite planning]].
                """,
                createdAt: ago(0, 0, 8), modifiedAt: ago(0, 0, 1), tags: ["planning"]
            ),
            NoteDocument(
                id: "f-launch", title: "Launch checklist",
                body: """
                - [x] Write launch announcement
                - [x] Update screenshots
                - [ ] Schedule the team review
                - [ ] Send the draft to early readers

                See [[Product roadmap]] for context.
                """,
                createdAt: ago(0, 0, 3), modifiedAt: ago(0, 0, 2), tags: ["planning"]
            ),
            NoteDocument(
                id: "f-offsite", title: "Offsite planning",
                body: """
                Two days in Lisbon, focused on planning and a long walk by the river.

                ## Day 1
                - Morning: roadmap review ([[Product roadmap]])
                - Afternoon: team retro

                ## Day 2
                - Morning: workshops
                - Afternoon: free time

                Open: venue shortlist (see [[Launch checklist]] for the date).
                """,
                createdAt: ago(0, 0, 4), modifiedAt: ago(0, 0, 3), tags: ["planning"]
            ),
            NoteDocument(
                id: "f-reading", title: "Reading list",
                body: """
                - [[Designing fluid interfaces]] — notes on touch, motion, and direct manipulation
                - The Design of Everyday Things — affordances and feedback
                - A Pattern Language — towns, buildings, and small details that fit
                """,
                createdAt: ago(0, 0, 6), modifiedAt: ago(0, 0, 4), tags: ["reference"]
            ),
            NoteDocument(
                id: "f-fluid", title: "Designing fluid interfaces",
                body: """
                Notes from the talk.

                - Response is the foundation: feedback starts on touch-down.
                - Motion should be interruptible and keep the user's velocity.
                - Anchor sheets and menus to the control that opened them.
                - Respect reduced motion with short cross-fades.

                See also [[Reading list]].
                """,
                createdAt: ago(0, 0, 6), modifiedAt: ago(0, 0, 5), tags: ["reference"]
            ),
            NoteDocument(
                id: "f-design-sync", title: "Meeting notes — Design sync",
                body: """
                Attendees: Maya, Sam, Raphaël

                ## Decisions
                - Onboarding moves to three screens.
                - The roadmap review happens before the offsite.

                ## Follow-ups
                - Sam drafts the onboarding copy
                - Maya checks the pricing question in [[Follow-up: pricing]]
                - Raphaël updates [[Product roadmap]]

                Next: [[Weekly review]].
                """,
                createdAt: ago(0, 2, 0), modifiedAt: ago(2, 0, 0), tags: ["meeting"]
            ),
            NoteDocument(
                id: "f-trip", title: "Trip packing list",
                body: """
                - [x] Passport
                - [ ] Charger and adapter
                - [ ] Walking shoes
                - [ ] Notebook
                """,
                createdAt: ago(0, 0, 7), modifiedAt: ago(0, 0, 6), tags: ["personal"]
            )
        ]

        let pWebsite = "p-website"
        let pOffsite = "p-offsite"
        let pPersonal = "p-personal"

        let projects: [ProjectItem] = [
            ProjectItem(id: pWebsite, name: "Website refresh", summary: "New landing page and clearer docs navigation.", status: .active, due: day(12, 17, 0), noteIDs: ["f-roadmap", "f-launch", "f-welcome"], tint: "indigo"),
            ProjectItem(id: pOffsite, name: "Team offsite", summary: "Two days in Lisbon: agenda and logistics.", status: .active, due: day(20, 17, 0), noteIDs: ["f-offsite", "f-launch"], tint: "orange"),
            ProjectItem(id: pPersonal, name: "Personal", summary: "Small things outside work.", status: .active, due: nil, noteIDs: ["f-trip"], tint: "green")
        ]

        let tasks: [TaskItem] = [
            TaskItem(id: "t1", title: "Review weekly plan", done: false, due: day(0, 17, 0), projectID: pWebsite, noteID: "f-weekly", createdAt: ago(0, 3, 0)),
            TaskItem(id: "t2", title: "Send design sync notes", done: false, due: day(0, 17, 0), projectID: pWebsite, noteID: "f-design-sync", createdAt: ago(0, 2, 0)),
            TaskItem(id: "t3", title: "Book offsite venue", done: false, due: day(1, 12, 0), projectID: pOffsite, noteID: "f-offsite", createdAt: ago(0, 5, 0)),
            TaskItem(id: "t4", title: "Draft launch checklist", done: true, due: day(1, 17, 0), projectID: pWebsite, noteID: "f-launch", createdAt: ago(0, 8, 0)),
            TaskItem(id: "t5", title: "Pick reading list for Friday", done: false, due: nil, projectID: nil, noteID: "f-reading", createdAt: ago(0, 0, 1)),
            TaskItem(id: "t6", title: "Renew passport", done: false, due: day(5, 9, 0), projectID: pPersonal, noteID: "f-trip", createdAt: ago(0, 0, 2))
        ]

        let events: [CalendarEvent] = [
            CalendarEvent(id: "e1", title: "Design sync", start: day(0, 10, 0), end: day(0, 10, 45), isAllDay: false, location: "Studio B", noteID: "f-design-sync", color: "indigo"),
            CalendarEvent(id: "e2", title: "Focus: roadmap draft", start: day(0, 11, 0), end: day(0, 12, 30), isAllDay: false, location: nil, noteID: "f-roadmap", color: "green"),
            CalendarEvent(id: "e3", title: "Lunch with Maya", start: day(0, 13, 0), end: day(0, 14, 0), isAllDay: false, location: "Café Nord", noteID: nil, color: "orange"),
            CalendarEvent(id: "e4", title: "Weekly review", start: day(0, 16, 30), end: day(0, 17, 0), isAllDay: false, location: nil, noteID: "f-weekly", color: "lavender"),
            CalendarEvent(id: "e5", title: "Offsite planning", start: day(1, 9, 30), end: day(1, 10, 30), isAllDay: false, location: nil, noteID: "f-offsite", color: "indigo"),
            CalendarEvent(id: "e6", title: "1:1 with Sam", start: day(2, 15, 0), end: day(2, 15, 30), isAllDay: false, location: nil, noteID: nil, color: "teal"),
            CalendarEvent(id: "e7", title: "Roadmap review", start: day(3, 14, 0), end: day(3, 15, 0), isAllDay: false, location: "Studio A", noteID: "f-roadmap", color: "indigo")
        ]

        let threads: [ChatThread] = [
            ChatThread(id: "th-plan", title: "Plan my day", updatedAt: ago(10, 0, 0)),
            ChatThread(id: "th-launch", title: "Launch note draft", updatedAt: ago(0, 24, 0))
        ]

        var messages: [String: [ChatMessage]] = [:]
        messages["th-plan"] = [
            ChatMessage(id: "m1", role: .assistant, text: "Good morning, Raphaël. Ask me about your day, tasks, or notes.", createdAt: ago(12, 0, 0)),
            ChatMessage(id: "m2", role: .user, text: "What's on today?", createdAt: ago(11, 0, 0)),
            ChatMessage(id: "m3", role: .assistant, text: "Today: Design sync at \(DateText.time(day(0, 10, 0))), a focus block on the roadmap at \(DateText.time(day(0, 11, 0))), lunch with Maya at \(DateText.time(day(0, 13, 0))), and weekly review at \(DateText.time(day(0, 16, 30))). Two tasks are due: Review weekly plan and Send design sync notes.", createdAt: ago(10, 0, 0))
        ]
        messages["th-launch"] = [
            ChatMessage(id: "m4", role: .user, text: "Draft a short launch intro.", createdAt: ago(0, 24, 0)),
            ChatMessage(id: "m5", role: .assistant, text: "Here's a start: Noura keeps your notes, tasks, and projects as plain files you own. Open the workspace on any device and pick up where you left off.", createdAt: ago(0, 24, 0).addingTimeInterval(20))
        ]

        let pdf = DemoAttachments.itineraryPDF()
        let image = DemoAttachments.diagramPNG()

        let attachments: [String: Data] = [
            "f-itinerary": pdf,
            "f-diagram": image
        ]

        var allFiles = files
        allFiles.append(
            FileNode(id: "f-diagram", parentID: folderAttachments, title: "workspace-diagram.png", kind: .image, modifiedAt: ago(0, 12, 0), byteSize: image.count)
        )
        allFiles.append(
            FileNode(id: "f-itinerary", parentID: folderAttachments, title: "travel-itinerary.pdf", kind: .pdf, modifiedAt: ago(0, 13, 0), byteSize: pdf.count)
        )

        return WorkspaceState(
            files: allFiles,
            notes: notes,
            tasks: tasks,
            projects: projects,
            events: events,
            threads: threads,
            messages: messages,
            attachments: attachments
        )
    }

    // MARK: - Field Notes

    private static func fieldNotesWorkspace(
        today: Date,
        now: Date,
        day: (Int, Int, Int) -> Date,
        ago: (Int, Int, Int) -> Date
    ) -> WorkspaceState {
        let folderFieldwork = "fld-fieldwork"

        let files: [FileNode] = [
            FileNode(id: folderFieldwork, parentID: nil, title: "Fieldwork", kind: .folder, modifiedAt: ago(0, 0, 2), byteSize: nil),
            FileNode(id: "f-market", parentID: folderFieldwork, title: "Market visit", kind: .note, modifiedAt: ago(0, 0, 2), byteSize: nil),
            FileNode(id: "f-interview", parentID: folderFieldwork, title: "Interview notes", kind: .note, modifiedAt: ago(0, 0, 3), byteSize: nil),
            FileNode(id: "f-ideas", parentID: nil, title: "Ideas", kind: .note, modifiedAt: ago(0, 0, 4), byteSize: nil)
        ]

        let notes: [NoteDocument] = [
            NoteDocument(
                id: "f-market", title: "Market visit",
                body: """
                Notes from the Saturday market. [[Interview notes]]

                - Stalls open at 8
                - Best light before 10
                - Try the bread stall by the bridge
                """,
                createdAt: ago(0, 0, 5), modifiedAt: ago(0, 0, 2), tags: ["field"]
            ),
            NoteDocument(
                id: "f-interview", title: "Interview notes",
                body: """
                Spoke with three makers about how they plan their week.

                - Paper lists are common
                - Photos of work in progress help
                - Everyone wants fewer apps

                See [[Market visit]].
                """,
                createdAt: ago(0, 0, 5), modifiedAt: ago(0, 0, 3), tags: ["field"]
            ),
            NoteDocument(
                id: "f-ideas", title: "Ideas",
                body: """
                - A weekly photo log
                - Map of local makers
                - Printable price cards
                """,
                createdAt: ago(0, 0, 5), modifiedAt: ago(0, 0, 4), tags: []
            )
        ]

        let project = ProjectItem(
            id: "p-fieldwork", name: "Fieldwork", summary: "Notes and photos from local makers.",
            status: .active, due: day(9, 17, 0), noteIDs: ["f-market", "f-interview"], tint: "teal"
        )

        let tasks: [TaskItem] = [
            TaskItem(id: "tf1", title: "Sort market photos", done: false, due: day(0, 17, 0), projectID: project.id, noteID: "f-market", createdAt: ago(0, 0, 2)),
            TaskItem(id: "tf2", title: "Follow up with studio", done: true, due: day(1, 12, 0), projectID: project.id, noteID: "f-interview", createdAt: ago(0, 0, 4))
        ]

        let events: [CalendarEvent] = [
            CalendarEvent(id: "te1", title: "Pick up prints", start: day(1, 17, 0), end: day(1, 17, 30), isAllDay: false, location: "Print shop", noteID: nil, color: "orange")
        ]

        return WorkspaceState(
            files: files,
            notes: notes,
            tasks: tasks,
            projects: [project],
            events: events,
            threads: [],
            messages: [:],
            attachments: [:]
        )
    }
}

// MARK: - Generated demo attachments

enum DemoAttachments {
    static func itineraryPDF() -> Data {
        let page = CGRect(x: 0, y: 0, width: 612, height: 792)
        let renderer = UIGraphicsPDFRenderer(bounds: page)
        return renderer.pdfData { context in
            context.beginPage()

            let titleStyle: [NSAttributedString.Key: Any] = [
                .font: UIFont.systemFont(ofSize: 30, weight: .bold),
                .foregroundColor: UIColor(red: 0.16, green: 0.14, blue: 0.42, alpha: 1)
            ]
            let headingStyle: [NSAttributedString.Key: Any] = [
                .font: UIFont.systemFont(ofSize: 15, weight: .semibold),
                .foregroundColor: UIColor(red: 0.16, green: 0.14, blue: 0.42, alpha: 1)
            ]
            let bodyStyle: [NSAttributedString.Key: Any] = [
                .font: UIFont.systemFont(ofSize: 13, weight: .regular),
                .foregroundColor: UIColor(white: 0.22, alpha: 1)
            ]

            ("Lisbon offsite" as NSString).draw(at: CGPoint(x: 54, y: 64), withAttributes: titleStyle)
            ("Two days of planning by the river" as NSString).draw(at: CGPoint(x: 54, y: 108), withAttributes: bodyStyle)

            UIColor(red: 0.40, green: 0.39, blue: 0.85, alpha: 0.25).setFill()
            UIRectFill(CGRect(x: 54, y: 144, width: 504, height: 2))

            ("Day 1 — Thursday" as NSString).draw(at: CGPoint(x: 54, y: 176), withAttributes: headingStyle)
            let dayOne = [
                "09:30  Arrive and settle in",
                "10:00  Roadmap review",
                "13:00  Lunch at the market",
                "15:00  Team retro",
                "18:30  Walk to the river"
            ]
            for (index, line) in dayOne.enumerated() {
                (line as NSString).draw(at: CGPoint(x: 54, y: 206 + CGFloat(index) * 24), withAttributes: bodyStyle)
            }

            ("Day 2 — Friday" as NSString).draw(at: CGPoint(x: 54, y: 366), withAttributes: headingStyle)
            let dayTwo = [
                "09:30  Workshops",
                "12:30  Lunch",
                "14:00  Open studio time",
                "17:00  Wrap-up and next steps"
            ]
            for (index, line) in dayTwo.enumerated() {
                (line as NSString).draw(at: CGPoint(x: 54, y: 396 + CGFloat(index) * 24), withAttributes: bodyStyle)
            }

            ("Venue: Casa do Rio, Avenida 24 · Confirmation 4821" as NSString)
                .draw(at: CGPoint(x: 54, y: 704), withAttributes: bodyStyle)
        }
    }

    static func diagramPNG() -> Data {
        let size = CGSize(width: 1200, height: 800)
        let renderer = UIGraphicsImageRenderer(size: size)
        let image = renderer.image { context in
            let cg = context.cgContext
            UIColor(red: 0.96, green: 0.95, blue: 1.0, alpha: 1).setFill()
            cg.fill(CGRect(origin: .zero, size: size))

            let ink = UIColor(red: 0.17, green: 0.16, blue: 0.25, alpha: 1)
            let brand = UIColor(red: 0.40, green: 0.39, blue: 0.85, alpha: 1)
            let lavender = UIColor(red: 0.59, green: 0.56, blue: 1.0, alpha: 1)

            ("Noura workspace map" as NSString).draw(
                at: CGPoint(x: 64, y: 56),
                withAttributes: [.font: UIFont.systemFont(ofSize: 40, weight: .bold), .foregroundColor: ink]
            )
            ("Ordinary files in one folder" as NSString).draw(
                at: CGPoint(x: 64, y: 110),
                withAttributes: [.font: UIFont.systemFont(ofSize: 22, weight: .regular), .foregroundColor: UIColor(white: 0.4, alpha: 1)]
            )

            let cards: [(CGRect, String, String, UIColor)] = [
                (CGRect(x: 64, y: 190, width: 300, height: 150), "Inbox", "Recent notes and what needs attention", brand),
                (CGRect(x: 400, y: 190, width: 300, height: 150), "Files", "Journal, Projects, Reference", lavender),
                (CGRect(x: 736, y: 190, width: 400, height: 150), "Markdown", "Files you can read without the app", UIColor(red: 0.18, green: 0.62, blue: 0.45, alpha: 1)),
                (CGRect(x: 64, y: 378, width: 300, height: 150), "Tasks", "Due dates and project links", UIColor(red: 0.86, green: 0.47, blue: 0.25, alpha: 1)),
                (CGRect(x: 400, y: 378, width: 300, height: 150), "Calendar", "Events beside daily notes", UIColor(red: 0.86, green: 0.47, blue: 0.25, alpha: 1)),
                (CGRect(x: 736, y: 378, width: 400, height: 150), "AI", "Orbs that read your workspace", brand)
            ]

            for (rect, title, subtitle, tint) in cards {
                let path = UIBezierPath(roundedRect: rect, cornerRadius: 24)
                UIColor.white.setFill()
                path.fill()
                tint.withAlphaComponent(0.16).setFill()
                UIBezierPath(roundedRect: CGRect(x: rect.minX + 24, y: rect.minY + 24, width: 48, height: 48), cornerRadius: 14).fill()

                (title as NSString).draw(
                    at: CGPoint(x: rect.minX + 24, y: rect.minY + 86),
                    withAttributes: [.font: UIFont.systemFont(ofSize: 26, weight: .semibold), .foregroundColor: ink]
                )
                (subtitle as NSString).draw(
                    at: CGPoint(x: rect.minX + 24, y: rect.minY + 120),
                    withAttributes: [.font: UIFont.systemFont(ofSize: 16, weight: .regular), .foregroundColor: UIColor(white: 0.42, alpha: 1)]
                )
            }

            ("index.sqlite rebuilds from the files" as NSString).draw(
                at: CGPoint(x: 64, y: 640),
                withAttributes: [.font: UIFont.systemFont(ofSize: 24, weight: .medium), .foregroundColor: ink]
            )
        }
        return image.pngData() ?? Data()
    }
}
