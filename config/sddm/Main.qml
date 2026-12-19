import QtQuick
import QtQuick.Effects

// Same layout as config/hypr/hyprlock.conf.template; change both together.

Rectangle {
    id: root
    width: 1920
    height: 1080
    color: config.background

    readonly property real unit: height / 1080
    property int sessionIndex: sessionModel.lastIndex >= 0 ? sessionModel.lastIndex : 0
    property string sessionName: ""
    property bool busy: false

    function login() {
        if (busy || user.text === "")
            return
        busy = true
        message.text = ""
        sddm.login(user.text, password.text, sessionIndex)
    }

    Connections {
        target: sddm
        function onLoginFailed() {
            root.busy = false
            password.text = ""
            password.failed = true
            password.forceActiveFocus()
        }
        function onInformationMessage(text) { message.text = text }
    }

    Image {
        id: wallpaper
        anchors.fill: parent
        source: config.wallpaper
        fillMode: Image.PreserveAspectCrop
    }
    MultiEffect {
        anchors.fill: parent
        source: wallpaper
        autoPaddingEnabled: false
        blurEnabled: true
        blur: 1
        blurMax: 64
    }
    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: 0.45
    }

    // Keeps the name of the selected session available to the label below.
    Repeater {
        model: sessionModel
        Item {
            required property int index
            required property string name
            readonly property bool selected: index === root.sessionIndex
            onSelectedChanged: if (selected) root.sessionName = name
            Component.onCompleted: if (selected) root.sessionName = name
        }
    }

    // Centers an item at hyprlock's "position = 0, y" (y goes up).
    component Label: Text {
        property real y0
        anchors.centerIn: parent
        anchors.verticalCenterOffset: -y0 * root.unit
        font.family: config.font
    }

    component Action: Text {
        id: action
        signal clicked()
        color: area.containsMouse ? config.accent : config.foreground
        font.family: config.font
        font.pixelSize: 14 * root.unit
        MouseArea {
            id: area
            anchors.fill: parent
            anchors.margins: -10 * root.unit
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: action.clicked()
        }
    }

    Label {
        id: clock
        y0: 170
        color: config.foreground
        font { pixelSize: 128 * root.unit; bold: true }
    }
    Label {
        id: date
        y0: 80
        color: config.accent
        font.pixelSize: 27 * root.unit
    }

    // Looks like plain text, but can be clicked to log in as someone else.
    TextInput {
        id: user
        anchors.centerIn: parent
        anchors.verticalCenterOffset: -20 * root.unit
        width: 320 * root.unit
        horizontalAlignment: TextInput.AlignHCenter
        clip: true
        text: userModel.lastUser
        color: config.muted
        selectionColor: config.accent
        font { family: config.font; pixelSize: 17 * root.unit }
        KeyNavigation.tab: password
        KeyNavigation.backtab: password
        onAccepted: password.forceActiveFocus()

        Text {
            anchors.centerIn: parent
            visible: user.text === "" && !user.activeFocus
            text: "Username"
            color: config.muted
            font: user.font
        }
    }

    Rectangle {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: 40 * root.unit
        // hyprlock draws its 2px outline outside the 320x54 field.
        width: 324 * root.unit
        height: 58 * root.unit
        radius: Number(config.radius)
        color: Qt.alpha(config.background, 0.8)
        border.width: 2
        border.color: password.failed ? config.error : config.accent

        TextInput {
            id: password
            property bool failed: false
            anchors.fill: parent
            anchors.margins: 14 * root.unit
            verticalAlignment: TextInput.AlignVCenter
            horizontalAlignment: TextInput.AlignHCenter
            clip: true
            echoMode: TextInput.Password
            passwordCharacter: "\u25CF"
            cursorDelegate: Item {}
            color: config.foreground
            selectionColor: config.accent
            font { family: config.font; pixelSize: 17 * root.unit }
            KeyNavigation.tab: user
            KeyNavigation.backtab: user
            onTextEdited: failed = false
            onAccepted: root.login()
        }
        Text {
            anchors.centerIn: parent
            visible: password.text === ""
            text: password.failed ? "Wrong password" : "Password"
            color: password.failed ? config.error : config.foreground
            font: password.font
        }
    }
    Label {
        id: message
        y0: -95
        color: config.error
        font.pixelSize: 16 * root.unit
    }

    Action {
        anchors { left: parent.left; bottom: parent.bottom; margins: 36 * root.unit }
        text: "Session: " + root.sessionName
        onClicked: root.sessionIndex = (root.sessionIndex + 1) % sessionModel.rowCount()
    }
    Row {
        anchors { right: parent.right; bottom: parent.bottom; margins: 36 * root.unit }
        spacing: 32 * root.unit
        Action { text: "Sleep"; visible: sddm.canSuspend; onClicked: sddm.suspend() }
        Action { text: "Restart"; visible: sddm.canReboot; onClicked: sddm.reboot() }
        Action { text: "Shut down"; visible: sddm.canPowerOff; onClicked: sddm.powerOff() }
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            const now = new Date()
            clock.text = Qt.formatTime(now, "hh:mm AP").slice(0, 5)
            date.text = Qt.formatDate(now, "dddd, dd MMMM")
        }
    }

    Component.onCompleted: user.text === "" ? user.forceActiveFocus() : password.forceActiveFocus()
}
