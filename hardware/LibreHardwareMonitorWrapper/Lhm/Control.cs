using LibreHardwareMonitor.Hardware;

namespace LibreHardwareMonitorWrapper.Lhm;

public class Control : BaseHardware
{
    private const int MaxRetries = 3;
    // The client can send the same value twice, because it reads the fans before setting them
    private const int RepeatsBeforeRetry = 3;

    private readonly ISensor _mSensor;
    private bool _isSetSpeed;
    private int _nbRepeats;
    private int _nbBusy;
    private DateTime _lastBusyLog;

    public Control(string id, string name, string info, ISensor sensor, int index) : base(id, name, info, index,
        HardwareType.Control)
    {
        _mSensor = sensor;
    }

    public int Value()
    {
        double temp = 0.0f;
        if (_mSensor.Value != null) temp = (double)_mSensor.Value;
        temp = Math.Round(temp);

        if (_isSetSpeed && (int)temp == (int)_mSensor.Control.SoftwareValue) _nbRepeats = 0;

        return (int)temp;
    }

    public int GetMinSpeed()
    {
        if (_mSensor.Control != null) return (int)_mSensor.Control.MinSoftwareValue;
        return 0;
    }

    public int GetMaxSpeed()
    {
        if (_mSensor.Control != null) return (int)_mSensor.Control.MaxSoftwareValue;
        return 100;
    }

    public void SetSpeed(int value)
    {
        if (_isSetSpeed && value == (int)_mSensor.Control.SoftwareValue)
        {
            _nbRepeats += 1;
            if (_nbRepeats % RepeatsBeforeRetry != 0 || _nbRepeats > MaxRetries * RepeatsBeforeRetry) return;

            // Lhm can lose a value when the chip is busy, and then ignores it because it didn't change.
            // After SetDefault, it always writes it.
            Logger.Info("Set control again: " + Name + " = " + value);
            _mSensor.Control.SetDefault();
        }
        else
        {
            _nbRepeats = 0;
        }

        LogIfChipIsBusy(value);

        _mSensor.Control.SetSoftware(value);
        _isSetSpeed = true;

        Logger.Debug("Set control: " + Name + " = " + value);
    }

    // At most one log per minute, with the number of times it happened
    private void LogIfChipIsBusy(int value)
    {
        if (!ChipLock.IsBusy()) return;

        _nbBusy += 1;
        if (DateTime.Now - _lastBusyLog < TimeSpan.FromMinutes(1)) return;

        Logger.Info("The chip is busy, this command can be lost: " + Name + " = " + value + " (" + _nbBusy + " times since the last log)");
        _nbBusy = 0;
        _lastBusyLog = DateTime.Now;
    }

    public void SetAuto()
    {
        if (_isSetSpeed == false)
        {
            Logger.Debug("Control already set to auto: " + Name);
            return;
        }

        _mSensor.Control.SetDefault();
        _isSetSpeed = false;
        Logger.Debug("Set control to auto: " + Name);
    }
}