#pragma once

// Backend objects expected by the original QML (same names as the Python side).
// All data flows through the cw2 core JSON bridge.

#include <QAbstractListModel>
#include <QFont>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QObject>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QPointer>
#include <QQuickWindow>
#include <QRegion>

#include <memory>

/// Mirrors the original WidgetsWindow window mask / click-through behaviour:
/// the full-screen transparent window stays interactive only over widgets; clicks elsewhere fall through.
class Cw2MaskController : public QObject
{
    Q_OBJECT
public:
    explicit Cw2MaskController(QObject* parent = nullptr);
    void requestUpdate();
private:
    void tick();
    void findWindow();
    void updateMask();
    void updateHover();
    void applyRegion(const QRegion& region);

    QPointer<QQuickWindow> m_window;
    QRegion m_region;
    bool m_acceptsInput = true;
    bool m_hoverFade = false;
    quint64 m_configRevision = 0;
    QTimer m_timer;
};

class Cw2Configs : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantMap data READ data NOTIFY dataChanged)
public:
    explicit Cw2Configs(QObject* parent = nullptr);
    QVariantMap data() const { return m_data; }
    Q_INVOKABLE void set(const QString& path, const QVariant& value);
    Q_INVOKABLE bool isKeyLocked(const QString& path) const;
    void reloadFromCore();
signals:
    void dataChanged();
private:
    void pollRevision();
    QVariantMap m_data;
    quint64 m_revision = 0;
    QTimer m_poll;
};

class Cw2ScheduleRuntime : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString currentTime READ currentTime NOTIFY updated)
    Q_PROPERTY(QVariantMap currentDate READ currentDate NOTIFY updated)
    Q_PROPERTY(int currentDayOfWeek READ currentDayOfWeek NOTIFY updated)
    Q_PROPERTY(int currentWeek READ currentWeek NOTIFY updated)
    Q_PROPERTY(int currentWeekOfCycle READ currentWeekOfCycle NOTIFY updated)
    Q_PROPERTY(QVariantList subjects READ subjects NOTIFY updated)
    Q_PROPERTY(QVariantMap scheduleMeta READ scheduleMeta NOTIFY updated)
    Q_PROPERTY(QVariantList currentDayEntries READ currentDayEntries NOTIFY updated)
    Q_PROPERTY(QVariantMap currentEntry READ currentEntry NOTIFY updated)
    Q_PROPERTY(QVariantList nextEntries READ nextEntries NOTIFY updated)
    Q_PROPERTY(int timeOffset READ timeOffset NOTIFY updated)
    Q_PROPERTY(QVariantMap remainingTime READ remainingTime NOTIFY updated)
    Q_PROPERTY(double progress READ progress NOTIFY updated)
    Q_PROPERTY(QString currentStatus READ currentStatus NOTIFY updated)
    Q_PROPERTY(QVariantMap currentSubject READ currentSubject NOTIFY updated)
    Q_PROPERTY(QString currentTitle READ currentTitle NOTIFY updated)
public:
    explicit Cw2ScheduleRuntime(QObject* parent = nullptr);

    QString currentTime() const;
    QVariantMap currentDate() const;
    int currentDayOfWeek() const;
    int currentWeek() const;
    int currentWeekOfCycle() const;
    QVariantList subjects() const;
    QVariantMap scheduleMeta() const;
    QVariantList currentDayEntries() const;
    QVariantMap currentEntry() const;
    QVariantList nextEntries() const;
    int timeOffset() const;
    QVariantMap remainingTime() const;
    double progress() const;
    QString currentStatus() const;
    QVariantMap currentSubject() const;
    QString currentTitle() const;

    Q_INVOKABLE void refresh();
signals:
    void updated();
    void currentsChanged(const QString& status);
private:
    QJsonObject m_snapshot;
    QString m_lastStatus;
    QTimer m_timer;
};

class Cw2ScheduleIO : public QObject
{
    Q_OBJECT
public:
    explicit Cw2ScheduleIO(QObject* parent = nullptr);
    Q_INVOKABLE int getImportMaxWeekCycle(const QString& file);
    Q_INVOKABLE QString selectImportFile(const QString& formatId);
    Q_INVOKABLE bool validateImportFile(const QString& file, const QString& formatId);
    Q_INVOKABLE bool importScheduleFile(const QString& file, const QString& formatId, const QString& name,
                                        const QString& startDate, int maxWeekCycle);
    Q_INVOKABLE bool exportToCSES(const QString& name);
};

class Cw2ScheduleManager : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString currentScheduleName READ currentScheduleName NOTIFY updated)
    Q_PROPERTY(QObject* scheduleIO READ scheduleIO CONSTANT)
public:
    explicit Cw2ScheduleManager(QObject* parent = nullptr);
    QString currentScheduleName() const;
    QObject* scheduleIO() const { return m_io; }
    Q_INVOKABLE QVariantList schedules() const;
    Q_INVOKABLE bool isReadonly(const QString& name = QString()) const;
    Q_INVOKABLE void load(const QString& name);
    Q_INVOKABLE void reload();
    Q_INVOKABLE bool save();
    Q_INVOKABLE bool create(const QString& name, const QString& startDate, int maxWeekCycle);
    Q_INVOKABLE bool deleteSchedule(const QString& name);
    Q_INVOKABLE bool rename(const QString& oldName, const QString& newName);
    Q_INVOKABLE bool duplicate(const QString& srcName, const QString& destName);
    Q_INVOKABLE bool exportSchedule(const QString& name, const QString& format);
    Q_INVOKABLE bool checkNameExists(const QString& name);
    Q_INVOKABLE void openSchedulesFolder();
    Q_INVOKABLE bool duplicateSchedules(const QVariantList& names);
    Q_INVOKABLE bool deleteSchedules(const QVariantList& names);
    Q_INVOKABLE bool exportSchedules(const QVariantList& names, const QString& format);
signals:
    void updated();
    void schedulesChanged();
    void scheduleSwitched(const QString& name);
private:
    Cw2ScheduleIO* m_io = nullptr;
};

class Cw2Translator : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString language READ language NOTIFY languageChanged)
public:
    explicit Cw2Translator(QObject* parent = nullptr);
    QString language() const;
    Q_INVOKABLE QString getLanguage() const;
    Q_INVOKABLE QString getSystemLanguage() const;
    Q_INVOKABLE void setLanguage(const QString& language);
signals:
    void languageChanged();
private:
    QString m_language;
};

class Cw2Notification : public QObject
{
    Q_OBJECT
public:
    explicit Cw2Notification(QObject* parent = nullptr);
    Q_INVOKABLE void notifyQmlReady();
    Q_INVOKABLE void notify(const QVariantMap& payload);
    Q_INVOKABLE void push(const QVariantMap& payload);
signals:
    void notified(const QVariantMap& payload);
};

class Cw2WidgetsBackend : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool classHideEnabled READ classHideEnabled NOTIFY classHideChanged)
    Q_PROPERTY(QVariantList classHideDays READ classHideDays NOTIFY classHideChanged)
    Q_PROPERTY(QString classHideStart READ classHideStart NOTIFY classHideChanged)
    Q_PROPERTY(QString classHideEnd READ classHideEnd NOTIFY classHideChanged)
public:
    explicit Cw2WidgetsBackend(QObject* parent = nullptr);
    bool classHideEnabled() const { return false; }
    QVariantList classHideDays() const { return {}; }
    QString classHideStart() const { return {}; }
    QString classHideEnd() const { return {}; }
    Q_INVOKABLE QVariantMap getDateTime() const;
    Q_INVOKABLE QVariantList getMembers() const { return {}; }
    Q_INVOKABLE void sayHello() {}
signals:
    void classHideChanged();
    void membersChanged();
};

class Cw2UtilsBackend : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantList shortcuts READ shortcuts NOTIFY shortcutsChanged)
    Q_PROPERTY(QVariantList availableShortcuts READ availableShortcuts NOTIFY shortcutsChanged)
    Q_PROPERTY(QVariantList allShortcuts READ allShortcuts NOTIFY shortcutsChanged)
    Q_PROPERTY(QVariantList extraSettings READ extraSettings NOTIFY extraSettingsChanged)
    Q_PROPERTY(QString licenseText READ licenseText CONSTANT)
public:
    explicit Cw2UtilsBackend(QObject* parent = nullptr);
    QVariantList shortcuts() const;
    QVariantList availableShortcuts() const;
    QVariantList allShortcuts() const { return m_catalog; }
    QVariantList extraSettings() const { return {}; }
    Q_INVOKABLE bool autostartSupported() const { return true; }
    Q_INVOKABLE bool autostartEnabled() const;
    QString licenseText() const;

    Q_INVOKABLE bool executeShortcut(const QString& shortcutId);
    Q_INVOKABLE bool setShortcutEnabled(const QString& shortcutId, bool enabled);
    Q_INVOKABLE bool moveShortcutTo(const QString& shortcutId, int targetIndex);
    Q_INVOKABLE void copyToClipboard(const QString& text) const;
    Q_INVOKABLE void setAutostart(bool enabled);
    Q_INVOKABLE bool getNotificationsEnabled() const;
    Q_INVOKABLE void setNotificationsEnabled(bool enabled);
    Q_INVOKABLE double getGlobalVolume() const;
    Q_INVOKABLE void setGlobalVolume(double volume);
    Q_INVOKABLE QString getGlobalLevelSound(int level) const;
    Q_INVOKABLE void playNotificationSoundLevel(int level);
    Q_INVOKABLE void selectNotificationSound(int level);
    Q_INVOKABLE QVariantList notificationProviders() const;
    Q_INVOKABLE void setNotificationProviderEnabled(const QString& id, bool enabled);
    Q_INVOKABLE void setNotificationProviderSystemNotify(const QString& id, bool enabled);
    Q_INVOKABLE void setNotificationProviderAppNotify(const QString& id, bool enabled);
    Q_INVOKABLE void setLogFilterText(const QString&) {}
    Q_INVOKABLE void setLogFilterLevel(int) {}
    Q_INVOKABLE QVariantList logs(int) const { return {}; }
    Q_INVOKABLE void clearLogs() {}
    Q_INVOKABLE void createDesktopShortcut() {}
    Q_INVOKABLE void debugNotificationProvider() {}

signals:
    void shortcutsChanged();
    void extraSettingsChanged();
    void autostartChanged();

private:
    QStringList configuredIds() const;
    void saveShortcuts(const QStringList& ids);
    QVariantList m_catalog;
};

class Cw2WidgetsModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(QString currentPreset READ currentPreset NOTIFY modelChanged)
    Q_PROPERTY(QVariantMap presets READ presets NOTIFY modelChanged)
    Q_PROPERTY(QVariantMap definitions READ definitions NOTIFY definitionChanged)
    Q_PROPERTY(QVariantList definitionsList READ definitionsList NOTIFY definitionChanged)
public:
    enum Roles {
        InstanceIdRole = Qt::UserRole + 1,
        TypeIdRole,
        NameRole,
        IconRole,
        QmlPathRole,
        BackendRole,
        SettingsRole,
        SettingsQmlRole,
        WidgetIdRole,
    };

    explicit Cw2WidgetsModel(Cw2WidgetsBackend* backend, QObject* parent = nullptr);

    int rowCount(const QModelIndex& parent = QModelIndex()) const override;
    QVariant data(const QModelIndex& index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    QString currentPreset() const { return m_currentPreset; }
    QVariantMap presets() const;
    QVariantMap definitions() const;
    QVariantList definitionsList() const;

    Q_INVOKABLE void addInstance(const QString& typeId);
    Q_INVOKABLE void removeInstance(const QString& instanceId);
    Q_INVOKABLE void moveInstance(int fromIndex, int toIndex);
    Q_INVOKABLE void updateSettings(const QString& instanceId, const QVariantMap& settings);
    Q_INVOKABLE void save_config();
    Q_INVOKABLE void load_preset(const QString& presetName);
    Q_INVOKABLE void updatePreset(const QString& presetName, const QVariantList& entries);
    Q_INVOKABLE void set_preset(const QString& presetName, const QVariantList& entries);

    void loadFromConfig();

signals:
    void modelChanged();
    void definitionChanged();

private:
    struct Instance {
        QString instanceId;
        QString typeId;
        QString name;
        QString icon;
        QString qmlPath;
        QObject* backend = nullptr;
        QVariantMap settings;
        QString settingsQml;
        QString widgetId;
    };

    void buildDefinitions();
    void syncPreset();
    const QVariantMap* definition(const QString& typeId) const;

    QList<Instance> m_instances;
    QMap<QString, QVariantMap> m_definitions;
    QMap<QString, QVariantList> m_presets;
    QString m_currentPreset;
    Cw2WidgetsBackend* m_backend = nullptr;
};

class Cw2ScheduleEditor : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantMap meta READ meta NOTIFY metaChanged)
    Q_PROPERTY(QVariantList subjects READ subjects NOTIFY subjectsChanged)
    Q_PROPERTY(QVariantList days READ days NOTIFY daysChanged)
    Q_PROPERTY(QVariantList entriesData READ entriesData NOTIFY entriesChanged)
    Q_PROPERTY(int entriesRevision READ entriesRevision NOTIFY entriesChanged)
    Q_PROPERTY(QVariantList overrides READ overrides NOTIFY overridesChanged)
    Q_PROPERTY(int overridesRevision READ overridesRevision NOTIFY overridesRevisionChanged)
    Q_PROPERTY(QVariantMap scheduleData READ scheduleData NOTIFY updated)
    Q_PROPERTY(QString filename READ filename NOTIFY updated)
    Q_PROPERTY(QString path READ path NOTIFY updated)
    Q_PROPERTY(bool dirty READ dirty NOTIFY dirtyChanged)
public:
    explicit Cw2ScheduleEditor(QObject* parent = nullptr);

    QVariantMap meta() const { return m_state.value(QStringLiteral("meta")).toMap(); }
    QVariantList subjects() const { return m_state.value(QStringLiteral("subjects")).toList(); }
    QVariantList days() const { return m_state.value(QStringLiteral("days")).toList(); }
    QVariantList entriesData() const { return m_state.value(QStringLiteral("entriesData")).toList(); }
    int entriesRevision() const { return m_state.value(QStringLiteral("entriesRevision")).toInt(); }
    QVariantList overrides() const { return m_state.value(QStringLiteral("overrides")).toList(); }
    int overridesRevision() const { return m_state.value(QStringLiteral("overridesRevision")).toInt(); }
    QVariantMap scheduleData() const { return m_state.value(QStringLiteral("scheduleData")).toMap(); }
    QString filename() const { return m_state.value(QStringLiteral("filename")).toString(); }
    QString path() const { return m_state.value(QStringLiteral("path")).toString(); }
    bool dirty() const { return m_state.value(QStringLiteral("dirty")).toBool(); }

    Q_INVOKABLE QString addSubject(const QString& name, const QString& teacher, const QString& icon,
                                   const QString& color, const QString& location, bool isLocal);
    Q_INVOKABLE void updateSubject(const QString& id, const QString& name, const QString& simplified,
                                   const QString& teacher, const QString& icon, const QString& color,
                                   const QString& location, bool isLocal);
    Q_INVOKABLE int removeSubjects(const QVariantList& ids);
    Q_INVOKABLE QString addDay(const QVariant& dayOfWeek, const QVariant& weeks, const QString& date);
    Q_INVOKABLE void updateDay(const QString& id, const QVariant& dayOfWeek, const QVariant& weeks, const QString& date);
    Q_INVOKABLE void removeDay(const QString& id);
    Q_INVOKABLE QString duplicateDay(const QString& id);
    Q_INVOKABLE QString addEntry(const QString& dayId, const QString& type, const QString& startTime,
                                 const QString& endTime, const QString& subjectId, const QString& title);
    Q_INVOKABLE void updateEntry(const QString& id, const QString& type, const QString& startTime,
                                 const QString& endTime, const QString& subjectId, const QString& title);
    Q_INVOKABLE void removeEntry(const QString& id);
    Q_INVOKABLE QString findOverride(const QString& entryId, const QVariant& dayOfWeek, const QVariant& weeks);
    Q_INVOKABLE bool addOverride(const QString& entryId, const QVariant& dayOfWeek, const QVariant& weeks,
                                 const QString& subjectId, const QString& title);
    Q_INVOKABLE bool updateOverride(const QString& id, const QString& subjectId, const QString& title);
    Q_INVOKABLE bool removeOverride(const QString& id);
    Q_INVOKABLE QString subjectNameById(const QString& id);
    Q_INVOKABLE QVariantList getEffectiveEntries(int week);
    Q_INVOKABLE QString getOverrideTitle(const QString& entryId, const QVariant& week, int dayOfWeek);
    Q_INVOKABLE bool setStartDate(const QString& date);
    Q_INVOKABLE bool setTimelineSettings(const QString& date, int maxWeeks);
    Q_INVOKABLE QString getStartDate();
    Q_INVOKABLE bool restoreDefaultSubjects();
    Q_INVOKABLE int getMaxWeekCycle();
    Q_INVOKABLE void markSaved();
    Q_INVOKABLE bool save();
    Q_INVOKABLE bool duplicateSchedules(const QVariantList& names);
    Q_INVOKABLE bool exportSchedules(const QVariantList& names, const QString& format);
    Q_INVOKABLE bool deleteSchedules(const QVariantList& names);

signals:
    void updated();
    void subjectsChanged();
    void daysChanged();
    void entriesChanged();
    void metaChanged();
    void overridesChanged();
    void overridesRevisionChanged();
    void dirtyChanged();

private:
    void poll();
    QVariantMap m_state;
    quint64 m_version = 0;
    QTimer m_timer;
};

class Cw2PluginManager : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantList plugins READ plugins NOTIFY pluginsChanged)
    Q_PROPERTY(int plazaUpdateCount READ plazaUpdateCount NOTIFY pluginsChanged)
    Q_PROPERTY(bool plazaInstallActive READ plazaInstallActive NOTIFY pluginsChanged)
    Q_PROPERTY(bool plazaUpdatesChecking READ plazaUpdatesChecking NOTIFY pluginsChanged)
    Q_PROPERTY(QVariantMap pluginUpdateStates READ pluginUpdateStates NOTIFY pluginsChanged)
public:
    explicit Cw2PluginManager(QObject* parent = nullptr);
    QVariantList plugins() const;
    int plazaUpdateCount() const { return 0; }
    bool plazaInstallActive() const { return false; }
    bool plazaUpdatesChecking() const { return false; }
    QVariantMap pluginUpdateStates() const { return {}; }
    Q_INVOKABLE bool isPluginEnabled(const QString& id) const;
    Q_INVOKABLE void setPluginEnabled(const QString& id, bool enabled);
    Q_INVOKABLE bool isPluginCompatible(const QString&) const { return true; }
    Q_INVOKABLE QString getAPIVersion() const { return QStringLiteral("0.6.0"); }
    Q_INVOKABLE QVariantList checkPluginConflicts() const { return {}; }
    Q_INVOKABLE void uninstallPlugin(const QString&) {}
    Q_INVOKABLE bool importPlugin(const QString&) { return false; }
    Q_INVOKABLE bool importPluginWithPath(const QString&) { return false; }
    Q_INVOKABLE void openPluginFolder() const;
    Q_INVOKABLE void openPlazaDownloads() {}
    Q_INVOKABLE void checkPlazaUpdates() {}
    Q_INVOKABLE void installPlazaUpdate(const QString&) {}
    Q_INVOKABLE void resumePluginInstall() {}
    Q_INVOKABLE void pausePluginInstall() {}
    Q_INVOKABLE void cancelPluginInstall() {}
    Q_INVOKABLE void installFromPlaza(const QString&) {}
    void reload();
signals:
    void pluginsChanged();
private:
    void loadPlugins();
    QVariantList m_plugins;
};

class Cw2ThemeManager : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString currentTheme READ currentTheme NOTIFY themeChanged)
    Q_PROPERTY(QVariantList themes READ themes NOTIFY themeChanged)
public:
    explicit Cw2ThemeManager(QObject* parent = nullptr);
    QString currentTheme() const;
    QVariantList themes() const;
    Q_INVOKABLE QVariantMap getThemeById(const QString& themeId) const;
    Q_INVOKABLE QString getAPIVersion() const;
    Q_INVOKABLE bool themeChange(const QString& themeId);
    Q_INVOKABLE bool isBuiltinTheme(const QString& themeId) const;
    Q_INVOKABLE void reload();
signals:
    void themeChanged();
    void widgetsReadyToReload();
    void themeReadyToReload();
    void themeReloadStarted();
};

class Cw2PathManager : public QObject
{
    Q_OBJECT
public:
    explicit Cw2PathManager(QObject* parent = nullptr);
    Q_INVOKABLE QString root(const QString& name) const;
    Q_INVOKABLE QString assets(const QString& name) const;
    Q_INVOKABLE QString qml(const QString& name) const;
    Q_INVOKABLE QString images(const QString& name) const;
};

class Cw2WindowManager : public QObject
{
    Q_OBJECT
public:
    explicit Cw2WindowManager(QObject* parent = nullptr);
    Q_INVOKABLE void openSettings();
    Q_INVOKABLE void closeSettings();
    Q_INVOKABLE void openWhatsNew();
    Q_INVOKABLE void closeWhatsNew();
    Q_INVOKABLE void openPlaza();
    Q_INVOKABLE void closePlaza();
    Q_INVOKABLE void openEditor();
    Q_INVOKABLE void closeEditor();
    Q_INVOKABLE void closeClassSwap();
    Q_INVOKABLE void closeThemeLoadError();
    Q_INVOKABLE void classSwapRestoreDiscard() {}
    Q_INVOKABLE void classSwapRestoreContinue() {}
    Q_INVOKABLE void reportThemeLoadFailure(const QString& themeId);
    Q_INVOKABLE void reportThemeLoadReady();
};

class Cw2AppCentral : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QObject* scheduleRuntime READ scheduleRuntime CONSTANT)
    Q_PROPERTY(QObject* scheduleManager READ scheduleManager CONSTANT)
    Q_PROPERTY(QObject* scheduleEditor READ scheduleEditor CONSTANT)
    Q_PROPERTY(QObject* translator READ translator CONSTANT)
    Q_PROPERTY(QObject* notification READ notification CONSTANT)
    Q_PROPERTY(bool safeMode READ safeMode CONSTANT)
    Q_PROPERTY(bool restartRequired READ restartRequired NOTIFY restartRequiredChanged)
public:
    explicit Cw2AppCentral(QObject* parent = nullptr);
    QObject* scheduleRuntime() const { return m_runtime; }
    QObject* scheduleManager() const { return m_manager; }
    QObject* scheduleEditor() const { return m_editor; }
    QObject* translator() const { return m_translator; }
    QObject* notification() const { return m_notification; }
    bool safeMode() const { return false; }
    bool restartRequired() const { return false; }
    Q_INVOKABLE QVariant getQFont(const QString& targetFont, const QString& fallbackFont) const;
    Q_INVOKABLE void quit();
    Q_INVOKABLE void restart();
    Q_INVOKABLE void init() {}
    Q_INVOKABLE void toggleWidgetsEditMode();
    Q_INVOKABLE void reportThemeLoadReady();
    Q_INVOKABLE void reportThemeLoadFailure(const QString& themeId);
    Q_INVOKABLE void openDebugger();
    Q_INVOKABLE void restartInSafeMode() {}
    void emitTrayShortcutRequested(const QString& shortcutId);
    void emitTogglePanelAtCursor();
signals:
    void togglePanel(const QVariant& pos);
    void trayShortcutRequested(const QVariant& shortcutId);
    void restartRequiredChanged();
    void retranslate();
private:
    Cw2ScheduleRuntime* m_runtime = nullptr;
    Cw2ScheduleManager* m_manager = nullptr;
    Cw2ScheduleEditor* m_editor = nullptr;
    Cw2Translator* m_translator = nullptr;
    Cw2Notification* m_notification = nullptr;
};

/// Aggregate object: owns every backend object exposed to QML.
class Cw2Backend : public QObject
{
    Q_OBJECT
public:
    explicit Cw2Backend(QObject* parent = nullptr);
    Cw2Configs* configs() const { return m_configs; }
    Cw2AppCentral* appCentral() const { return m_appCentral; }
    Cw2WidgetsModel* widgetsModel() const { return m_widgetsModel; }
    Cw2ThemeManager* themeManager() const { return m_themeManager; }
    Cw2PathManager* pathManager() const { return m_pathManager; }
    Cw2WindowManager* windowManager() const { return m_windowManager; }
    Cw2UtilsBackend* utilsBackend() const { return m_utilsBackend; }
    Cw2PluginManager* pluginManager() const { return m_pluginManager; }
private:
    Cw2Configs* m_configs = nullptr;
    Cw2WidgetsBackend* m_widgetsBackend = nullptr;
    Cw2WidgetsModel* m_widgetsModel = nullptr;
    Cw2AppCentral* m_appCentral = nullptr;
    Cw2ThemeManager* m_themeManager = nullptr;
    Cw2PathManager* m_pathManager = nullptr;
    Cw2WindowManager* m_windowManager = nullptr;
    Cw2UtilsBackend* m_utilsBackend = nullptr;
    Cw2MaskController* m_maskController = nullptr;
    Cw2PluginManager* m_pluginManager = nullptr;
};

std::unique_ptr<Cw2Backend> cw2_backend_new();

/// Called from the Rust tray: open the original quick panel at the cursor position.
void cw2_emit_toggle_panel();

/// Schedule opening the quick panel after a delay (debug only).
void cw2_schedule_open_panel(int delayMs);

/// Debug helper: grab every visible top-level window to PNG after a delay.
void cw2_grab_windows(int delayMs);