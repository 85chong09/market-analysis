import baostock as bs
import pandas as pd
from datetime import datetime, timedelta

def test_all_intervals():
    print("=" * 60)
    print("Baostock 数据源全周期测试")
    print("=" * 60)
    
    lg = bs.login()
    if lg.error_code != '0':
        print(f"登录失败: {lg.error_msg}")
        return
    
    print(f"登录成功: {lg.error_msg}")
    
    test_cases = [
        ("sz.300059", "东方财富", "股票"),
        ("sh.511380", "国债ETF", "基金"),
    ]
    
    intervals = [
        ('1', '1分钟'),
        ('5', '5分钟'),
        ('15', '15分钟'),
        ('30', '30分钟'),
        ('60', '60分钟'),
        ('d', '日线'),
    ]
    
    end_date = datetime.now().strftime('%Y-%m-%d')
    start_date = (datetime.now() - timedelta(days=30)).strftime('%Y-%m-%d')
    
    results = []
    
    for code, name, type_ in test_cases:
        print(f"\n{'='*60}")
        print(f"测试 {name} ({code}) - {type_}")
        print(f"{'='*60}")
        
        for freq, interval_name in intervals:
            if freq == 'd':
                fields = "date,code,open,high,low,close,volume,amount"
            else:
                fields = "date,time,code,open,high,low,close,volume,amount"
            
            rs = bs.query_history_k_data_plus(
                code,
                fields,
                start_date=start_date,
                end_date=end_date,
                frequency=freq,
                adjustflag="2"
            )
            
            if rs.error_code == '0':
                data_list = []
                while (rs.error_code == '0') & rs.next():
                    data_list.append(rs.get_row_data())
                
                count = len(data_list)
                status = "成功" if count > 0 else "无数据"
                
                print(f"  [{interval_name}]: {count} 条数据 - {status}")
                
                if count > 0:
                    columns = rs.fields.split(',') if isinstance(rs.fields, str) else rs.fields
                    df = pd.DataFrame(data_list, columns=columns)
                    results.append({
                        'code': code,
                        'name': name,
                        'type': type_,
                        'interval': interval_name,
                        'freq': freq,
                        'count': count,
                        'first_date': df.iloc[0]['date'] if 'date' in df.columns else 'N/A',
                        'last_date': df.iloc[-1]['date'] if 'date' in df.columns else 'N/A',
                    })
            else:
                print(f"  [{interval_name}]: 查询失败 - {rs.error_msg}")
    
    bs.logout()
    
    print("\n" + "=" * 60)
    print("测试结果汇总")
    print("=" * 60)
    
    for r in results:
        print(f"\n{r['name']} ({r['code']}) - {r['interval']}:")
        print(f"  数据条数: {r['count']}")
        print(f"  时间范围: {r['first_date']} ~ {r['last_date']}")
    
    return results

if __name__ == '__main__':
    test_all_intervals()
