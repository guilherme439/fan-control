using LibreHardwareMonitor.Hardware;

namespace LibreHardwareMonitorWrapper.Lhm;

public class Control : BaseHardware
{
    // The fan obeys when its value is this close to the one we set, in percentage
    private const int Tolerance = 2;
    // How many times in a row the fan can disobey before we force the write
    private const int Patience = 5;
    private const int MaxForcedWrites = 2;

    private readonly ISensor _mSensor;
    private bool _isSetSpeed;
    private int _nbDisobeyed;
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

        var isObeying = _isSetSpeed && Math.Abs(temp - _mSensor.Control.SoftwareValue) <= Tolerance;
        if (isObeying) _nbDisobeyed = 0;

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
        var isSameValue = _isSetSpeed && value == (int)_mSensor.Control.SoftwareValue;
        if (isSameValue)
        {
            _nbDisobeyed += 1;
            if (_nbDisobeyed % Patience == 0 && _nbDisobeyed <= Patience * MaxForcedWrites) ForceWrite(value);
            return;
        }

        _nbDisobeyed = 0;
        LogIfChipIsBusy(value);
        _mSensor.Control.SetSoftware(value);
        _isSetSpeed = true;

        Logger.Debug("Set control: " + Name + " = " + value);
    }

    // Lhm loses a value when the chip is busy, and then ignores the same value.
    // Giving the fan back to the BIOS first forces lhm to write it again.
    private void ForceWrite(int value)
    {
        Logger.Info("Force control: " + Name + " = " + value);
        _mSensor.Control.SetDefault();
        _mSensor.Control.SetSoftware(value);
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